//! TLPI §37 — Daemon creation via the classic double-fork technique.
//!
//! A Unix daemon is a process that runs in the background with no controlling
//! terminal.  The standard procedure (TLPI §37.2) involves:
//! 1. First `fork()`: parent exits so the child is not a process group leader,
//!    which is required for `setsid(2)` to succeed.
//! 2. `setsid(2)`: start a new session; the child becomes the session leader.
//!    A session leader can acquire a controlling terminal, which we don't want.
//! 3. Second `fork()`: parent exits again.  The grandchild is no longer a
//!    session leader and therefore cannot acquire a controlling terminal.
//! 4. Set umask to 0 (so the daemon can create files with any permission).
//! 5. Change working directory to `/` (avoids keeping a filesystem mounted).
//! 6. Close all inherited file descriptors (avoids leaking parent's fds).
//! 7. Reopen fd 0/1/2 to `/dev/null` so stdio operations don't fail.
//!
//! Key syscalls: `fork(2)`, `setsid(2)`, `chdir(2)`, `umask(2)`, `dup2(2)`.
use std::os::fd::AsRawFd as _;

use nix::unistd::dup2;
use rustix::fs::{Mode, OFlags, open};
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
        // First fork: child is not a process group leader, enabling setsid().
        // libc::_exit is used (not std::process::exit) to avoid flushing Rust
        // stdio buffers that were partially written by the parent before fork.
        match kernel_fork().map_err(|_| DaemonError::Fork)? {
            Fork::ParentOf(_) => libc::_exit(0),
            Fork::Child(_) => {}
        }

        // setsid(2): create a new session; child becomes session leader.
        // Detaches from any controlling terminal inherited from parent.
        setsid().map_err(|_| DaemonError::Setsid)?;

        // Second fork: grandchild is not the session leader so it cannot
        // accidentally acquire a new controlling terminal (SVR4 behaviour).
        match kernel_fork().map_err(|_| DaemonError::Fork)? {
            Fork::ParentOf(_) => libc::_exit(0),
            Fork::Child(_) => {}
        }

        if flags & BD_NO_UMASK0 == 0 {
            // Clear umask so the daemon can create files with any permission.
            umask(Mode::empty());
        }

        if flags & BD_NO_CHDIR == 0 {
            // chdir("/") prevents the daemon from holding a filesystem mounted.
            chdir("/").map_err(|_| DaemonError::Chdir)?;
        }

        if flags & BD_NO_CLOSE_FILES == 0 {
            // Close all fds inherited from parent — avoids leaking open files.
            let maxfd = getrlimit(Resource::Nofile)
                .current
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or(BD_MAX_CLOSE);
            for fd in 0..maxfd {
                // SAFETY: fd is a raw number in range; libc::close silently returns
                // -1 on EBADF without panicking (unlike rustix which debug_asserts).
                libc::close(fd);
            }
        }

        if flags & BD_NO_REOPEN_STD_FDS == 0 {
            // SAFETY: fd 0 is a valid raw file descriptor.
            libc::close(0);

            // After closing fd 0, the next open() gets fd 0 back (lowest available).
            // Opening /dev/null with RDWR gives a safe sink/source for stdio.
            let null = open("/dev/null", OFlags::RDWR, Mode::empty())
                .map_err(|_| DaemonError::OpenDevNull)?;
            if null.as_raw_fd() != 0 {
                return Err(DaemonError::OpenDevNull);
            }

            // dup2(0, 1): make stdout a duplicate of /dev/null.
            // dup2(0, 2): make stderr a duplicate of /dev/null.
            dup2(0, 1).map_err(|_| DaemonError::Dup2)?;
            dup2(0, 2).map_err(|_| DaemonError::Dup2)?;

            // fd 0 stays open; prevent OwnedFd from closing it on drop.
            std::mem::forget(null);
        }
    }

    Ok(())
}
