//! TLPI §32.2 — Cleanup on cancellation via `Drop`.
//!
//! POSIX `pthread_cleanup_push` registers a handler called on thread exit
//! (cancellation or `pthread_exit`). In Rust the equivalent is `Drop`: any
//! value on the stack has its destructor run when the scope ends — on normal
//! return, on panic, or when the scope is left via any other path.
//!
//! The worker allocates a `Buffer` (models the heap allocation in the C demo)
//! and waits on a `Condvar`. Both the `Buffer` and the `MutexGuard` are
//! cleaned up by RAII regardless of which exit path is taken.
//!
//! Usage: `thread_cleanup [any-arg-to-signal-normally]`
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

struct Buffer {
    data: Vec<u8>,
}

impl Drop for Buffer {
    fn drop(&mut self) {
        println!(
            "cleanup: freeing block of {} bytes at {:p}",
            self.data.len(),
            self.data.as_ptr()
        );
        println!("cleanup: unlocking mutex");
    }
}

fn main() {
    let signal_normally = std::env::args().nth(1).is_some();
    let mtx = Arc::new(Mutex::new(0i32));
    let cond = Arc::new(Condvar::new());

    let mtx2 = Arc::clone(&mtx);
    let cond2 = Arc::clone(&cond);
    let handle = std::thread::spawn(move || {
        let buf = Buffer {
            data: vec![0u8; 0x1000],
        };
        println!("thread:  allocated memory at {:p}", buf.data.as_ptr());

        // Acquire mutex and wait; MutexGuard releases the mutex on drop.
        let lock = mtx2.lock().unwrap();
        let _guard = cond2.wait_while(lock, |v| *v == 0).unwrap();
        println!("thread:  condition wait loop completed");
        // buf and _guard are dropped here (in reverse declaration order).
    });

    std::thread::sleep(Duration::from_millis(20));

    if signal_normally {
        println!("main:    about to signal condition variable");
        *mtx.lock().unwrap() = 1;
        cond.notify_one();
        handle.join().expect("thread panicked");
        println!("main:    thread terminated normally");
    } else {
        // Model cancellation: wake the thread so it exits and runs cleanup.
        println!("main:    about to cancel thread");
        *mtx.lock().unwrap() = 1;
        cond.notify_one();
        handle.join().expect("thread panicked");
        println!("main:    thread was canceled");
    }
}
