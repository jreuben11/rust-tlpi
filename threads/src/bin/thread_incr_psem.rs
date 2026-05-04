//! TLPI §30.2 (semaphore variant) — Counter protected by a POSIX unnamed semaphore.
//!
//! Two threads each increment a shared counter `loops` times, acquiring an
//! unnamed semaphore (initialized with value 1) before each read-modify-write
//! and releasing it after. The semaphore acts as a mutex: only one thread may
//! be in the critical section at a time, so no updates are lost.
//!
//! POSIX unnamed semaphores (`sem_init`/`sem_wait`/`sem_post`/`sem_destroy`)
//! are not wrapped by nix 0.29; they are called directly via `libc`.
//!
//! Usage: `thread_incr_psem [num-loops]`
use std::sync::Arc;

struct Semaphore(Box<libc::sem_t>);

impl Semaphore {
    fn new(value: u32) -> Self {
        let mut sem = Box::new(unsafe { std::mem::zeroed::<libc::sem_t>() });
        // SAFETY: sem is heap-allocated (stable address), pshared=0 (thread-local).
        let rc = unsafe { libc::sem_init(sem.as_mut(), 0, value) };
        assert_eq!(rc, 0, "sem_init failed");
        Self(sem)
    }

    fn wait(&self) {
        // SAFETY: sem was initialised by sem_init and is alive for the duration.
        let rc = unsafe { libc::sem_wait(std::ptr::from_ref(self.0.as_ref()).cast_mut()) };
        assert_eq!(rc, 0, "sem_wait failed");
    }

    fn post(&self) {
        // SAFETY: same lifetime guarantee as wait().
        let rc = unsafe { libc::sem_post(std::ptr::from_ref(self.0.as_ref()).cast_mut()) };
        assert_eq!(rc, 0, "sem_post failed");
    }
}

impl Drop for Semaphore {
    fn drop(&mut self) {
        // SAFETY: sem is still initialised when Drop runs.
        unsafe { libc::sem_destroy(self.0.as_mut()) };
    }
}

// SAFETY: sem_t can be accessed from multiple threads when guarded by sem_wait/post.
unsafe impl Send for Semaphore {}
unsafe impl Sync for Semaphore {}

fn main() {
    let loops: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);

    let sem = Arc::new(Semaphore::new(1));
    let glob = Arc::new(std::sync::atomic::AtomicU64::new(0));

    let (s1, g1) = (Arc::clone(&sem), Arc::clone(&glob));
    let t1 = std::thread::spawn(move || {
        for _ in 0..loops {
            s1.wait();
            let v = g1.load(std::sync::atomic::Ordering::Relaxed);
            g1.store(v + 1, std::sync::atomic::Ordering::Relaxed);
            s1.post();
        }
    });

    let (s2, g2) = (Arc::clone(&sem), Arc::clone(&glob));
    let t2 = std::thread::spawn(move || {
        for _ in 0..loops {
            s2.wait();
            let v = g2.load(std::sync::atomic::Ordering::Relaxed);
            g2.store(v + 1, std::sync::atomic::Ordering::Relaxed);
            s2.post();
        }
    });

    t1.join().expect("thread 1 panicked");
    t2.join().expect("thread 2 panicked");

    println!("glob = {}", glob.load(std::sync::atomic::Ordering::SeqCst));
}
