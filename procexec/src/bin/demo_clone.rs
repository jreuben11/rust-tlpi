//! TLPI §28.2 — `clone(2)` with selectable resource-sharing flags.
//!
//! Linux `clone(2)` is the low-level primitive behind `fork(2)`, `vfork(2)`, and
//! `pthread_create(3)`. Optional flags control which resources the child shares
//! with its parent: `CLONE_VM` (virtual memory), `CLONE_FILES` (fd table),
//! `CLONE_FS` (filesystem root/cwd/umask), `CLONE_SIGHAND` (signal dispositions).
//!
//! Without `CLONE_VM` the child gets a copy-on-write address space, so its writes
//! are invisible to the parent (like `fork()`). With `CLONE_VM` the child shares
//! the parent's virtual memory directly, making stores immediately visible.
//!
//! Key syscalls: `clone(2)`, `waitpid(2)`.
//!
//! Usage: `demo_clone [flags]`
//!   flags: `v`=`CLONE_VM`  `d`=`CLONE_FILES`  `f`=`CLONE_FS`  `s`=`CLONE_SIGHAND`
use std::sync::atomic::{AtomicI32, Ordering};

use nix::sched::{CloneFlags, clone as nix_clone};
use nix::sys::wait::waitpid;
use nix::unistd::{getpid, getppid};

// Used to demonstrate whether the child's store is visible in the parent.
static SHARED: AtomicI32 = AtomicI32::new(0);

const STACK_SIZE: usize = 65_536;

fn main() {
    let flags_arg = std::env::args().nth(1).unwrap_or_default();
    let mut flags = CloneFlags::empty();
    for c in flags_arg.chars() {
        match c {
            'v' => flags |= CloneFlags::CLONE_VM,
            'd' => flags |= CloneFlags::CLONE_FILES,
            'f' => flags |= CloneFlags::CLONE_FS,
            's' => flags |= CloneFlags::CLONE_SIGHAND,
            _ => {}
        }
    }

    println!("Parent: PID={} PPID={}", getpid(), getppid());

    let mut stack = vec![0u8; STACK_SIZE];

    // SAFETY: the callback only calls safe operations (println, atomic store, flush).
    // The parent calls waitpid() immediately after clone, ensuring the callback
    // completes before the parent's stack frame (containing the closure) is unwound.
    let child_pid = unsafe {
        nix_clone(
            Box::new(|| {
                println!("Child:  PID={} PPID={}", getpid(), getppid());
                SHARED.store(42, Ordering::SeqCst);
                // Flush before returning; nix's clone shim calls _exit which skips flush.
                let _ = std::io::Write::flush(&mut std::io::stdout());
                0
            }),
            &mut stack,
            flags,
            // Send SIGCHLD to parent on child exit so waitpid() can reap normally.
            Some(libc::SIGCHLD),
        )
    };

    let child_pid = match child_pid {
        Ok(p) => p,
        Err(e) => {
            eprintln!("clone: {e}");
            std::process::exit(1);
        }
    };

    match waitpid(child_pid, None) {
        Ok(_) => {}
        Err(e) => {
            eprintln!("waitpid: {e}");
            std::process::exit(1);
        }
    }

    let val = SHARED.load(Ordering::SeqCst);
    if flags.contains(CloneFlags::CLONE_VM) {
        println!("SHARED={val}  CLONE_VM: child write visible to parent (expected 42)");
    } else {
        println!("SHARED={val}  no CLONE_VM: child write isolated by CoW (expected 0)");
    }
}
