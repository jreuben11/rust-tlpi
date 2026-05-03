use std::os::fd::AsRawFd as _;

use nix::unistd::dup2;
use rustix::fs::{Mode, OFlags, open};
use rustix::io;
use rustix::process::{Resource, chdir, getrlimit, setsid, umask};
use rustix::runtime::{Fork, kernel_fork};
use thiserror::Error;

pub const BD_NO_CHDIR: u32 = 0x01;
pub const BD_NO_CLOSE_FILES: u32 = 0x02;
pub const BD_NO_REOPEN_STD_FDS: u32 = 0x04;
pub const BD_NO_UMASK0: u32 = 0x08;

const BD_MAX_CLOSE: i32 = 8192;

#[derive(Debug, Error)]
pub enum DaemonError {
    #[error("fork() failed")]
    Fork,
    #[error("setsid() failed")]
    Setsid,
    #[error("chdir(\"/\") failed")]
    Chdir,
    #[error("open(\"/dev/null\") failed or returned unexpected fd")]
    OpenDevNull,
    #[error("dup2() to std fd failed")]
    Dup2,
}

/// Daemonise the calling process using the classic double-fork technique.
///
/// Both parent processes exit via `_exit(0)` so that Rust drop handlers and
/// stdio buffers of the original caller are not flushed in the wrong process.
///
/// # Errors
///
/// Returns a [`DaemonError`] if any syscall in the daemonisation sequence fails.
///
/// # Safety
///
/// Must be called from a single-threaded context. Calling from a multi-threaded
/// process is undefined behaviour per POSIX because only async-signal-safe functions
/// may be used in the child between `fork()` and `exec()`.
pub unsafe fn become_daemon(flags: u32) -> Result<(), DaemonError> {
    // SAFETY: see function-level safety doc.
    unsafe {
        // First fork — detach from the terminal.
        // libc::_exit is used (not std::process::exit) to avoid flushing Rust
        // stdio buffers that were partially written by the parent before fork.
        match kernel_fork().map_err(|_| DaemonError::Fork)? {
            Fork::ParentOf(_) => libc::_exit(0),
            Fork::Child(_) => {}
        }

        setsid().map_err(|_| DaemonError::Setsid)?;

        // Second fork — ensure we can never regain a controlling terminal.
        match kernel_fork().map_err(|_| DaemonError::Fork)? {
            Fork::ParentOf(_) => libc::_exit(0),
            Fork::Child(_) => {}
        }

        if flags & BD_NO_UMASK0 == 0 {
            umask(Mode::empty());
        }

        if flags & BD_NO_CHDIR == 0 {
            chdir("/").map_err(|_| DaemonError::Chdir)?;
        }

        if flags & BD_NO_CLOSE_FILES == 0 {
            let maxfd = getrlimit(Resource::Nofile)
                .current
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or(BD_MAX_CLOSE);
            for fd in 0..maxfd {
                // SAFETY: fd is a raw number in range; EBADF errors are silently ignored.
                io::close(fd);
            }
        }

        if flags & BD_NO_REOPEN_STD_FDS == 0 {
            // SAFETY: fd 0 is a valid raw file descriptor.
            io::close(0);

            // After closing fd 0, the next open() gets fd 0 back.
            let null = open("/dev/null", OFlags::RDWR, Mode::empty())
                .map_err(|_| DaemonError::OpenDevNull)?;
            if null.as_raw_fd() != 0 {
                return Err(DaemonError::OpenDevNull);
            }

            // Redirect stdout and stderr to /dev/null using nix for the typed interface.
            dup2(0, 1).map_err(|_| DaemonError::Dup2)?;
            dup2(0, 2).map_err(|_| DaemonError::Dup2)?;

            // fd 0 stays open; prevent OwnedFd from closing it on drop.
            std::mem::forget(null);
        }
    }

    Ok(())
}
