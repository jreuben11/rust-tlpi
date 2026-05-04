//! TLPI — fork with `clone3(2)` and `CLONE_PIDFD` to get a pidfd for the child (Linux 5.3).
//!
//! Forks a child, obtains a pidfd via `CLONE_PIDFD`, waits for it to exit,
//! then closes the pidfd.
//!
//! Usage: `clone3_pidfd`
use std::os::fd::FromRawFd as _;

use anyhow::Result;

fn run() -> Result<()> {
    let mut pidfd_raw: libc::c_int = -1;
    let mut args = libc::clone_args {
        // CLONE_PIDFD requests a pidfd for the child.
        flags: u64::from(libc::CLONE_PIDFD as u32),
        pidfd: std::ptr::addr_of_mut!(pidfd_raw) as usize as u64,
        child_tid: 0,
        parent_tid: 0,
        exit_signal: libc::SIGCHLD as u64,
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
        // Child process — just exit.
        // SAFETY: _exit does not return and does not flush buffers (safe after fork-like clone3).
        unsafe { libc::_exit(0) };
    }

    // Parent: clone3 returned the child pid; pidfd_raw now holds a valid pidfd.
    // SAFETY: clone3 with CLONE_PIDFD filled pidfd_raw with a valid file descriptor.
    let pidfd = unsafe { std::os::fd::OwnedFd::from_raw_fd(pidfd_raw) };
    // pid is positive (validated above); truncation to pid_t is safe on Linux (max 2^22).
    #[allow(clippy::cast_possible_truncation)]
    let child_pid = pid as libc::pid_t;
    println!("Forked child pid={child_pid}, pidfd={pidfd_raw}");

    // Wait for child.
    let mut status: libc::c_int = 0;
    // SAFETY: waitpid is called with the valid child pid returned by clone3.
    unsafe { libc::waitpid(child_pid, &raw mut status, 0) };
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
