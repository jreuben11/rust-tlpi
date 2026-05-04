//! TLPI — fork with `clone3(2)` + `CLONE_PIDFD`: atomically obtain a pidfd for the child (Linux 5.3).
//!
//! The classic `fork(2)` + `pidfd_open(2)` pattern has a TOCTOU race: between fork and
//! `pidfd_open`, the child might exit and its PID be reused by an unrelated process.
//! `clone3(2)` with `CLONE_PIDFD` solves this atomically: the kernel fills `pidfd` with
//! a valid file descriptor for the child before returning to the parent, so the pidfd is
//! guaranteed to refer to *this* child even if it exits immediately.
//! The pidfd can be used with `poll(2)`/`epoll(2)` to wait for child exit without signals,
//! with `pidfd_send_signal(2)` to signal it race-free, and with `pidfd_getfd(2)` to
//! duplicate its open file descriptors.
//!
//! Usage: `clone3_pidfd`
use std::os::fd::FromRawFd as _;

use anyhow::Result;

fn run() -> Result<()> {
    let mut pidfd_raw: libc::c_int = -1;
    let mut args = libc::clone_args {
        // CLONE_PIDFD: kernel writes the child's pidfd into the `pidfd` field.
        flags: u64::from(libc::CLONE_PIDFD as u32),
        // The kernel writes the new fd number here before returning to the parent.
        pidfd: std::ptr::addr_of_mut!(pidfd_raw) as usize as u64,
        child_tid: 0,
        parent_tid: 0,
        // exit_signal = SIGCHLD: send SIGCHLD to the parent when the child exits (like fork).
        exit_signal: libc::SIGCHLD as u64,
        // stack=0 means the child inherates a copy-on-write copy of the parent's stack (fork-like).
        stack: 0,
        stack_size: 0,
        tls: 0,
        set_tid: 0,
        set_tid_size: 0,
        cgroup: 0,
    };

    // SAFETY: clone3 args are correctly initialised; pidfd points to a local variable.
    let pid = unsafe {
        libc::syscall(
            libc::SYS_clone3,
            std::ptr::addr_of_mut!(args),
            std::mem::size_of::<libc::clone_args>(),
        )
    };

    if pid < 0 {
        return Err(anyhow::anyhow!(
            "clone3: {}",
            std::io::Error::last_os_error()
        ));
    }

    if pid == 0 {
        // Child process — just exit immediately to demonstrate pidfd stays valid after child death.
        // SAFETY: _exit does not return and does not flush buffers (safe after fork-like clone3).
        unsafe { libc::_exit(0) };
    }

    // Parent: clone3 returned the child's PID and pidfd_raw was atomically filled by the kernel.
    // SAFETY: clone3 with CLONE_PIDFD filled pidfd_raw with a valid file descriptor.
    let pidfd = unsafe { std::os::fd::OwnedFd::from_raw_fd(pidfd_raw) };
    // pid is positive (validated above); truncation to pid_t is safe on Linux (max 2^22).
    #[allow(clippy::cast_possible_truncation)]
    let child_pid = pid as libc::pid_t;
    println!("Forked child pid={child_pid}, pidfd={pidfd_raw}");

    // waitpid reaps the zombie; without this the child lingers as a zombie
    // even though its pidfd keeps it addressable until the fd is closed.
    let mut status: libc::c_int = 0;
    // SAFETY: waitpid is called with the valid child pid returned by clone3.
    unsafe { libc::waitpid(child_pid, &raw mut status, 0) };
    // Dropping the OwnedFd closes the pidfd, releasing the kernel's reference to the child.
    drop(pidfd);
    println!("Child exited, pidfd closed");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
