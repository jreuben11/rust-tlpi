//! TLPI §55.6 — PID file with `F_SETLK` exclusive lock (fail-fast singleton guard).
//!
//! A PID file is a well-known convention for system daemons to advertise their PID
//! and enforce single-instance execution. The correct implementation uses `fcntl(2)`
//! `F_SETLK` (non-blocking exclusive write lock) rather than `O_EXCL` creation:
//!
//!   1. Open/create the PID file (`O_RDWR | O_CREAT`).
//!   2. Attempt a whole-file write lock with `F_SETLK` (fail immediately if locked).
//!   3. Truncate and write the current PID.
//!
//! Using `F_SETLK` instead of checking file existence avoids a stale-PID problem:
//! if the previous daemon died without deleting its PID file, `F_SETLK` still
//! succeeds because the lock is automatically released when the fd is closed.
//!
//! Key syscalls: `open(2)`, `fcntl(F_SETLK)`, `ftruncate(2)`, `write(2)`.
//! Usage: `create_pid_file pidfile`
use std::os::fd::{AsFd as _, AsRawFd as _};

use anyhow::{Context, Result};
use nix::fcntl::{FcntlArg, fcntl};
use rustix::fs::{Mode, OFlags, ftruncate, open};

fn lock_pid_file(path: &str) -> Result<rustix::fd::OwnedFd> {
    let fd = open(
        path,
        OFlags::RDWR | OFlags::CREATE,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {path}"))?;

    #[allow(clippy::cast_possible_truncation)] // POSIX lock constants (0/1/2) fit in i16
    let flock = libc::flock {
        l_type: libc::F_WRLCK as i16, // exclusive write lock
        l_whence: libc::SEEK_SET as i16,
        l_start: 0, // lock starts at offset 0
        l_len: 0,   // l_len=0 means "lock to EOF" — covers the entire file
        l_pid: 0,
    };
    // `F_SETLK` (non-blocking): if another process already holds any conflicting lock,
    // this returns immediately with `EACCES`/`EAGAIN` instead of sleeping.
    fcntl(fd.as_raw_fd(), FcntlArg::F_SETLK(&flock))
        .context("F_SETLK: another instance already running?")?;

    // Truncate to zero before writing so a previously longer PID doesn't linger.
    ftruncate(fd.as_fd(), 0).context("ftruncate")?;

    // Write our PID so admins can inspect the file to find the running daemon.
    let pid_str = format!("{}\n", std::process::id());
    rustix::io::write(fd.as_fd(), pid_str.as_bytes()).context("write pid")?;

    Ok(fd)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} pidfile", args[0]);

    let _fd = lock_pid_file(&args[1])?;
    println!(
        "PID {} holds lock on {:?} — press Enter to exit",
        std::process::id(),
        args[1]
    );
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok();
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
    use std::fs;

    use tempfile::tempdir;

    use super::lock_pid_file;

    #[test]
    fn test_lock_pid_file_creates_file_and_writes_current_pid() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.pid");
        let path_str = path.to_str().unwrap();

        let _fd = lock_pid_file(path_str).unwrap();

        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content, format!("{}\n", std::process::id()));
    }

    #[test]
    fn test_lock_pid_file_truncates_stale_content() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("stale.pid");
        // Write content longer than any PID to verify truncation removes every byte.
        fs::write(&path, b"999999999999\ntrailing garbage\n").unwrap();

        let _fd = lock_pid_file(path.to_str().unwrap()).unwrap();

        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content, format!("{}\n", std::process::id()));
    }

    #[test]
    fn test_lock_pid_file_lock_releases_on_fd_drop() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("drop.pid");
        let path_str = path.to_str().unwrap();

        // Acquire lock, then drop the fd — releasing the POSIX lock.
        let fd = lock_pid_file(path_str).unwrap();
        drop(fd);

        // A second acquisition on the same path must succeed.
        let _fd2 = lock_pid_file(path_str).expect("lock should succeed after first fd is dropped");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{}\n", std::process::id())
        );
    }

    #[test]
    fn test_lock_pid_file_errors_on_nonexistent_parent_dir() {
        let result = lock_pid_file("/nonexistent/path/that/cannot/exist.pid");
        assert!(result.is_err(), "expected error for uncreateable path");
    }
}
