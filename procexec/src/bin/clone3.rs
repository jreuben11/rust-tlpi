//! TLPI §28 supplement — `clone3(2)` extended interface with `CLONE_PIDFD` `[A]`.
//!
//! `clone3(2)` (Linux 5.3) replaces `clone(2)` with a structured `clone_args`
//! parameter instead of individual flags passed in CPU registers.  Key benefits:
//!
//! * `CLONE_PIDFD` — atomically delivers a pidfd for the child before the syscall
//!   returns to the parent, eliminating the TOCTOU race in the `fork+pidfd_open`
//!   pattern.  Even if the child exits before the parent executes its first
//!   instruction, the pidfd remains valid and refers unambiguously to *this* child.
//! * `exit_signal` field — the signal sent to the parent on child exit is specified
//!   in the struct rather than as a bitmask in the flags word.
//! * Extensible — future kernel versions can grow `clone_args` by passing a larger
//!   `size`; the kernel validates the size field and zeroes unknown fields.
//!
//! This binary forks a child using `clone3` with `CLONE_PIDFD`, prints the child
//! PID and the pidfd descriptor number, waits for the child, then closes the pidfd.
//! It is `[A]`-tagged because `clone3` requires Linux 5.3+ and is best exercised
//! inside a dedicated container.
//!
//! Usage: `clone3`
use std::os::fd::FromRawFd as _;

use anyhow::Result;

fn run() -> Result<()> {
    // [A]-tag guard: clone3 with CLONE_PIDFD is best run in an isolated container.
    if std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_err() {
        eprintln!(
            "clone3: set TLPI_ALLOW_DESTRUCTIVE=1 to run (requires Linux 5.3+; \
             run inside a container)"
        );
        std::process::exit(0);
    }

    let mut pidfd_raw: libc::c_int = -1;

    let mut args = libc::clone_args {
        // CLONE_PIDFD: kernel writes the child's pidfd into the `pidfd` field
        // before clone3 returns to the parent — no TOCTOU window.
        flags: u64::from(libc::CLONE_PIDFD as u32),
        // The kernel fills this with the new file descriptor number.
        pidfd: std::ptr::addr_of_mut!(pidfd_raw) as usize as u64,
        child_tid: 0,
        parent_tid: 0,
        // exit_signal = SIGCHLD so waitpid() works the same as after fork().
        exit_signal: libc::SIGCHLD as u64,
        // stack=0 → child gets a copy-on-write copy of the parent's address space (fork-like).
        stack: 0,
        stack_size: 0,
        tls: 0,
        set_tid: 0,
        set_tid_size: 0,
        cgroup: 0,
    };

    // SAFETY: clone_args is correctly initialised; pidfd points to a valid local variable.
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
        // Child: print own PID and exit immediately.
        // SAFETY: _exit does not flush stdio buffers, which is correct after a fork-like clone.
        unsafe { libc::_exit(0) };
    }

    // Parent path: clone3 returned the child's kernel PID and the kernel atomically
    // filled pidfd_raw with a valid file descriptor.
    // SAFETY: pidfd_raw was filled by the kernel's clone3 implementation.
    let pidfd = unsafe { std::os::fd::OwnedFd::from_raw_fd(pidfd_raw) };

    // pid > 0 guaranteed above; safe truncation on Linux (max PID is 2^22 < i32::MAX).
    #[allow(clippy::cast_possible_truncation)]
    let child_pid = pid as libc::pid_t;
    println!("clone3: child pid={child_pid}, pidfd={pidfd_raw}");

    // waitpid reaps the zombie; the pidfd keeps the child's kernel slot alive until
    // we close it, enabling safe operations like pidfd_send_signal even after exit.
    let mut status: libc::c_int = 0;
    // SAFETY: child_pid is the valid PID returned by clone3 for our direct child.
    unsafe { libc::waitpid(child_pid, &raw mut status, 0) };

    // Dropping the OwnedFd closes the pidfd, releasing the kernel reference.
    drop(pidfd);
    println!("clone3: child reaped, pidfd closed");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use std::mem;

    #[test]
    fn test_clone_args_zero_init_is_valid() {
        // SAFETY: libc::clone_args is a plain C struct; all-zeros is a defined state
        // (no flags, no stack — equivalent to a bare fork with exit_signal=0).
        let args: libc::clone_args = unsafe { mem::zeroed() };
        assert_eq!(args.flags, 0);
        assert_eq!(args.exit_signal, 0);
        assert_eq!(args.stack, 0);
    }

    #[test]
    fn test_clone_args_size_at_least_ver0() {
        // Linux defines CLONE_ARGS_SIZE_VER0=64 bytes (the initial struct layout).
        // Verify the libc binding is at least that large; future kernel extensions
        // grow the struct and the kernel validates via the size argument.
        assert!(
            mem::size_of::<libc::clone_args>() >= 64,
            "clone_args must be at least 64 bytes (CLONE_ARGS_SIZE_VER0)"
        );
    }

    #[test]
    fn test_clone_args_pidfd_field_addressable() {
        let mut args: libc::clone_args = unsafe { mem::zeroed() };
        let mut fd: libc::c_int = -1;
        // Confirm that the pidfd field can accept a pointer-as-integer, which is
        // how the kernel writes back the new file descriptor number.
        args.pidfd = std::ptr::addr_of_mut!(fd) as usize as u64;
        assert_ne!(
            args.pidfd, 0,
            "pidfd field should hold a valid pointer value"
        );
    }
}
