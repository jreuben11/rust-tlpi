//! TLPI §24.6 (Exercise 24-2) — File-descriptor independence through `vfork(2)`.
//!
//! Although `vfork(2)` shares the parent's virtual address space, each process
//! has its own kernel-side file-descriptor table. A `close(2)` in the child
//! does NOT close the file descriptor in the parent. This contrasts with the
//! shared memory: variable writes in the child ARE visible to the parent.
//!
//! This binary demonstrates fd independence:
//! 1. vfork — child closes `STDOUT_FILENO`, then `_exit(2)`.
//! 2. Parent resumes: closes `STDOUT_FILENO` once (succeeds — child's close had
//!    no effect), then closes it a second time (fails with `EBADF`).
//!
//! Because stdout is closed before the parent's `println!`, results are written
//! to stderr. Exit code 0 means the test confirmed fd independence.
//!
//! Key syscalls: `vfork(2)`, `close(2)`.
//!
//! Usage: `vfork_fd_test`
fn main() {
    // SAFETY: vfork is safe in a single-threaded process; child must only call
    // execve or _exit before returning.
    // libc::vfork is deprecated in the libc crate (see rust-lang/libc#1596)
    // but there is no safe alternative for demonstrating TLPI §24.6 semantics.
    #[allow(deprecated)]
    let pid = unsafe { libc::vfork() };
    if pid == 0 {
        // Child: close stdout fd. This affects only the child's fd table.
        // SAFETY: fd 1 is valid and open.
        unsafe {
            libc::close(libc::STDOUT_FILENO);
            libc::_exit(0);
        }
    } else if pid < 0 {
        eprintln!("vfork: {}", std::io::Error::last_os_error());
        std::process::exit(1);
    }

    // Parent resumes here. The child's close(STDOUT_FILENO) did not affect us.
    // First close: should succeed (STDOUT_FILENO is still open in parent).
    let r1 = unsafe { libc::close(libc::STDOUT_FILENO) };
    // Second close: should fail with EBADF (fd is now closed in parent).
    let r2 = unsafe { libc::close(libc::STDOUT_FILENO) };

    if r1 == 0 && r2 == -1 {
        eprintln!("confirmed: vfork child fd-close did not affect parent");
    } else {
        eprintln!("unexpected: r1={r1} r2={r2} (expected 0, -1)");
        std::process::exit(1);
    }
}
