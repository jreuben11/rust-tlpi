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
