//! PTY helper library for TLPI §64 examples.
//!
//! Provides `pty_master_open` (POSIX `posix_openpt` sequence) and `pty_fork`
//! (fork with the child's stdio connected to the slave end of a pty pair).

use std::ffi::CString;
use std::os::fd::{AsFd as _, FromRawFd as _, IntoRawFd as _, OwnedFd, RawFd};

use nix::unistd::Pid;
use rustix::fs::{Mode, OFlags};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Os(#[from] rustix::io::Errno),
    #[error("{0}")]
    Nix(#[from] nix::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Open a POSIX pseudoterminal master and return `(master_fd, slave_name)`.
///
/// Performs the standard `posix_openpt` / `grantpt` / `unlockpt` / `ptsname`
/// sequence required before opening the slave side.
///
/// # Errors
/// Returns `Error::Os` if any of `posix_openpt`, `grantpt`, `unlockpt`, or
/// `ptsname` fails (e.g. no free ptys available: `EAGAIN`).
pub fn pty_master_open() -> Result<(OwnedFd, CString)> {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
    // grantpt adjusts slave ownership; on Linux the kernel handles this.
    grantpt(&master)?;
    // unlockpt clears the slave's lock flag set by posix_openpt.
    unlockpt(&master)?;
    let name = ptsname(&master, Vec::new())?;
    Ok((master, name))
}

/// Result of `pty_fork`: which side of the fork are we?
pub enum ForkChild {
    /// Caller is the parent; holds the master fd and the child's PID.
    Parent {
        master_fd: OwnedFd,
        child_pid: Pid,
        slave_name: CString,
    },
    /// Caller is the child; stdin/stdout/stderr are the pty slave.
    Child,
}

/// Fork, connecting the child's stdio to a new pty slave.
///
/// The child receives a new session (`setsid`), acquires the slave as its
/// controlling terminal (`TIOCSCTTY`), and has stdin/stdout/stderr dup'd to
/// the slave fd.  The parent gets back the master fd and the child's PID.
///
/// # Errors
/// Returns `Error::Os` or `Error::Nix` if any syscall fails.
pub fn pty_fork() -> Result<ForkChild> {
    let (master_fd, slave_name) = pty_master_open()?;
    // Disown before fork so neither side auto-closes via Drop.
    let master_raw: RawFd = master_fd.into_raw_fd();

    // SAFETY: single-threaded context; no mutexes held across the fork point.
    let fork_result = unsafe { nix::unistd::fork() }.map_err(Error::Nix)?;

    match fork_result {
        nix::unistd::ForkResult::Parent { child } => {
            // SAFETY: master_raw is a valid, open fd in the parent.
            let master_fd = unsafe { OwnedFd::from_raw_fd(master_raw) };
            Ok(ForkChild::Parent {
                master_fd,
                child_pid: child,
                slave_name,
            })
        }
        nix::unistd::ForkResult::Child => {
            // Close master — child only needs the slave side.
            // SAFETY: master_raw is valid in the child (dup'd across fork).
            unsafe { libc::close(master_raw) };

            // Detach from any existing session/controlling terminal.
            rustix::process::setsid().map_err(Error::Os)?;

            // Open slave — O_NOCTTY so we can call TIOCSCTTY explicitly.
            let slave_fd = rustix::fs::open(
                slave_name.as_c_str(),
                OFlags::RDWR | OFlags::NOCTTY,
                Mode::empty(),
            )
            .map_err(Error::Os)?;

            // Make the slave the controlling terminal for this new session.
            rustix::process::ioctl_tiocsctty(&slave_fd).map_err(Error::Os)?;

            // Redirect stdio to the slave terminal.
            rustix::stdio::dup2_stdin(slave_fd.as_fd()).map_err(Error::Os)?;
            rustix::stdio::dup2_stdout(slave_fd.as_fd()).map_err(Error::Os)?;
            rustix::stdio::dup2_stderr(slave_fd.as_fd()).map_err(Error::Os)?;
            // slave_fd (fd > 2) is dropped here; O_CLOEXEC not needed since
            // dup2 gives us new fds 0/1/2 without it.
            Ok(ForkChild::Child)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::fd::AsRawFd as _;

    use super::*;

    #[test]
    fn test_pty_master_open_returns_pts_path() {
        let (master, name) = pty_master_open().expect("pty_master_open");
        let s = name.to_string_lossy();
        assert!(s.starts_with("/dev/pts/"), "expected /dev/pts/N, got {s}");
        assert!(master.as_raw_fd() > 2, "master fd should be > stderr");
    }

    #[test]
    fn test_pty_master_open_twice_gives_different_fds() {
        let (m1, n1) = pty_master_open().expect("first open");
        let (m2, _n2) = pty_master_open().expect("second open");
        assert_ne!(
            m1.as_raw_fd(),
            m2.as_raw_fd(),
            "each open gets a distinct fd"
        );
        // Slave indices are typically different too.
        let _ = n1;
    }
}
