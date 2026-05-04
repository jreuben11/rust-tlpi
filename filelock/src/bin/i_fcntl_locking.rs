//! TLPI §55.3 — POSIX record (byte-range) locking via `fcntl(2)`.
//!
//! Unlike `flock(2)` (which locks the whole file), POSIX locks let you lock
//! arbitrary byte ranges within a file independently. This enables fine-grained
//! concurrent access — for example, a database can lock individual pages.
//!
//! Lock types:
//!   - `F_RDLCK` (shared): multiple readers can hold it simultaneously.
//!   - `F_WRLCK` (exclusive): no other lock of any type can coexist.
//!   - `F_UNLCK`: releases a previously acquired lock on a range.
//!
//! `F_SETLK` fails immediately if the lock cannot be acquired; `F_SETLKW` blocks
//! until the lock becomes available (or a signal interrupts the wait).
//!
//! POSIX locks are per-process: all fds in a process share the same lock state for
//! a given file, and locks are silently released when *any* fd to the file closes.
//!
//! Key syscalls: `open(2)`, `fcntl(F_SETLK)`, `fcntl(F_SETLKW)`.
//! Usage: `i_fcntl_locking file {r|w|u} start length [wait]`
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use nix::fcntl::{FcntlArg, fcntl};
use rustix::fs::{Mode, OFlags, open};

/// Acquire (or release) a POSIX byte-range lock on `path`.
///
/// Returns the open `OwnedFd`; the lock is held until that fd is dropped.
fn lock_range(
    path: &str,
    lock_type: &str,
    start: i64,
    length: i64,
    wait: bool,
) -> Result<rustix::fd::OwnedFd> {
    let fd = open(
        path,
        OFlags::RDWR | OFlags::CREATE,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {path}"))?;

    let l_type = match lock_type {
        "r" => libc::F_RDLCK,
        "w" => libc::F_WRLCK,
        "u" => libc::F_UNLCK,
        _ => anyhow::bail!("unknown lock type {lock_type:?}; use r, w, or u"),
    };

    #[allow(clippy::cast_possible_truncation)] // POSIX lock constants (0/1/2) fit in i16
    let flock = libc::flock {
        l_type: l_type as i16,
        l_whence: libc::SEEK_SET as i16, // offsets are relative to the start of the file
        l_start: start,
        l_len: length, // 0 means "from l_start to EOF"
        l_pid: 0,      // kernel fills this in on F_GETLK; ignored for set operations
    };

    // `F_SETLKW` blocks if the lock is contested; `F_SETLK` returns EAGAIN immediately.
    let cmd = if wait {
        FcntlArg::F_SETLKW(&flock)
    } else {
        FcntlArg::F_SETLK(&flock)
    };
    fcntl(fd.as_raw_fd(), cmd).context("fcntl F_SETLK")?;
    Ok(fd)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() >= 5,
        "Usage: {} file {{r|w|u}} start length [wait]",
        args[0]
    );

    let lock_type = args[2].as_str();
    let start: i64 = args[3].parse().context("start must be an integer")?;
    let length: i64 = args[4].parse().context("length must be an integer")?;
    let wait = args.get(5).is_some_and(|s| s == "wait");

    let _fd = lock_range(&args[1], lock_type, start, length, wait)?;

    let label = match lock_type {
        "r" => "read",
        "w" => "write",
        _ => "unlock",
    };
    println!(
        "PID {} {label} lock: start={start} len={length} on {:?} — press Enter to release",
        std::process::id(),
        args[1],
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
    use tempfile::tempdir;

    use super::lock_range;

    #[test]
    fn test_lock_range_write_lock_succeeds() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("wlock.dat").to_str().unwrap().to_owned();
        let _fd = lock_range(&path, "w", 0, 0, false).expect("write lock");
    }

    #[test]
    fn test_lock_range_read_lock_succeeds() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("rlock.dat").to_str().unwrap().to_owned();
        let _fd = lock_range(&path, "r", 0, 0, false).expect("read lock");
    }

    #[test]
    fn test_lock_range_partial_range() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("partial.dat").to_str().unwrap().to_owned();
        // Lock only bytes 10–20 (length=10).
        let _fd = lock_range(&path, "w", 10, 10, false).expect("partial range lock");
    }

    #[test]
    fn test_lock_range_unlock_on_unlocked_file_is_no_op() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("unlock.dat").to_str().unwrap().to_owned();
        // F_UNLCK on a file with no prior lock is always successful.
        let _fd = lock_range(&path, "u", 0, 0, false).expect("unlock no-op");
    }

    #[test]
    fn test_lock_range_rejects_unknown_lock_type() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("bad.dat").to_str().unwrap().to_owned();
        assert!(lock_range(&path, "z", 0, 0, false).is_err());
    }

    #[test]
    fn test_lock_range_errors_on_nonexistent_parent() {
        assert!(lock_range("/no/such/dir/file.dat", "w", 0, 0, false).is_err());
    }
}
