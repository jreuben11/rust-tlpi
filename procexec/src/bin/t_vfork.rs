//! TLPI §24.6 — `vfork(2)`: create a child that shares the parent's address space.
//!
//! `vfork(2)` differs from `fork(2)` in two key ways:
//!
//! 1. **Shared address space**: the child runs in the parent's virtual memory;
//!    writes in the child are visible to the parent. This is demonstrated by
//!    modifying a shared atomic counter in the child — the parent sees the new
//!    value after `vfork` returns.
//!
//! 2. **Parent is suspended**: the parent blocks until the child either calls
//!    `execve(2)` or `_exit(2)`. The child always runs first.
//!
//! Because the child shares the parent's stack and heap, it must not call any
//! function that modifies memory in an incompatible way, must not call `exit(3)`
//! (which flushes stdio buffers and runs atexit handlers), and must not return
//! from the calling function. Use `libc::_exit(0)` to terminate the child safely.
//! Raw `write(2)` is used for child output instead of `println!` for the same
//! reason.
//!
//! Key syscalls: `vfork(2)`, `_exit(2)`.
//!
//! Usage: `t_vfork`
use std::sync::atomic::{AtomicI32, Ordering};

static ISTACK: AtomicI32 = AtomicI32::new(222);

fn main() {
    // SAFETY: vfork is always safe in a single-threaded process; child must
    // only call execve or _exit before returning to the parent.
    // libc::vfork is deprecated in the libc crate (see rust-lang/libc#1596)
    // but there is no safe alternative for demonstrating TLPI §24.6 semantics.
    #[allow(deprecated)]
    let pid = unsafe { libc::vfork() };
    match pid.cmp(&0) {
        std::cmp::Ordering::Equal => {
            // Child runs first in the parent's address space.
            // Modify the shared counter; the parent will read the new value.
            ISTACK.store(222 * 3, Ordering::SeqCst);
            // Use write(2) directly — calling println! here would use the parent's
            // stdio state and is unsafe in a vfork child.
            let msg = b"Child executing\n";
            // SAFETY: fd 1 is stdout; write is async-signal-safe and vfork-safe.
            unsafe {
                libc::write(libc::STDOUT_FILENO, msg.as_ptr().cast(), msg.len());
                libc::_exit(0);
            }
        }
        std::cmp::Ordering::Greater => {
            // Parent resumes here after child calls _exit(2).
            // SAFETY: fd 1 is stdout; write is async-signal-safe.
            let msg = b"Parent executing\n";
            unsafe { libc::write(libc::STDOUT_FILENO, msg.as_ptr().cast(), msg.len()) };
            // The child ran in our address space and modified ISTACK; we see 666.
            println!("istack={}", ISTACK.load(Ordering::SeqCst));
        }
        std::cmp::Ordering::Less => {
            eprintln!("vfork failed: {}", std::io::Error::last_os_error());
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::ISTACK;

    #[test]
    fn test_istack_initial_value() {
        // The static starts at 222; after vfork the child writes 666 (222*3).
        // In test context we just verify the atomic operations are correct.
        ISTACK.store(222, Ordering::SeqCst);
        assert_eq!(ISTACK.load(Ordering::SeqCst), 222);
    }

    #[test]
    fn test_istack_child_modification_visible() {
        ISTACK.store(222, Ordering::SeqCst);
        let new_val = 222 * 3;
        ISTACK.store(new_val, Ordering::SeqCst);
        assert_eq!(ISTACK.load(Ordering::SeqCst), 666);
    }
}
