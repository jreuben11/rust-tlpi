//! TLPI §55.3 — Querying byte-range locks with `fcntl(F_GETLK)`.
//!
//! `F_GETLK` answers the question: "would this `F_SETLK` request succeed?"
//! You pass a `struct flock` describing the lock you want; the kernel modifies it
//! in place to describe the first conflicting lock it finds. If no conflict exists
//! the kernel sets `l_type` to `F_UNLCK`.
//!
//! This is useful for diagnostic tools and deadlock-detection: you can determine
//! which PID holds a blocking lock without actually trying to acquire it.
//! Note that `F_GETLK` is advisory — the conflicting lock may be released before
//! a subsequent `F_SETLK`, so you still need to handle `EAGAIN` on the real attempt.
//!
//! Key syscalls: `open(2)`, `fcntl(F_GETLK)`.
//! Usage: `region_locking file {r|w} start length`
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use nix::fcntl::{FcntlArg, fcntl};
use rustix::fs::{Mode, OFlags, open};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 5,
        "Usage: {} file {{r|w}} start length",
        args[0]
    );

    let path = &args[1];
    let lock_type = args[2].as_str();
    let start: i64 = args[3].parse().context("start")?;
    let length: i64 = args[4].parse().context("length")?;

    let fd = open(
        path,
        OFlags::RDWR | OFlags::CREATE,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {path}"))?;

    let l_type = match lock_type {
        "r" => libc::F_RDLCK,
        "w" => libc::F_WRLCK,
        _ => anyhow::bail!("use 'r' or 'w'"),
    };
    #[allow(clippy::cast_possible_truncation)] // POSIX lock constants (0/1/2) fit in i16
    let mut flock = libc::flock {
        l_type: l_type as i16,
        l_whence: libc::SEEK_SET as i16,
        l_start: start,
        l_len: length,
        l_pid: 0,
    };

    // `F_GETLK` modifies `flock` in place: on return, `l_type == F_UNLCK` means no
    // conflict; otherwise `l_pid`, `l_start`, and `l_len` describe the blocking lock.
    fcntl(fd.as_raw_fd(), FcntlArg::F_GETLK(&mut flock)).context("F_GETLK")?;

    #[allow(clippy::cast_possible_truncation)] // POSIX lock constants fit in i16
    if flock.l_type == libc::F_UNLCK as i16 {
        println!("No conflicting lock on {path:?} [{start}, {length}]");
    } else {
        #[allow(clippy::cast_possible_truncation)]
        let kind = if flock.l_type == libc::F_RDLCK as i16 {
            "read"
        } else {
            "write"
        };
        // `l_pid` is the PID of the process holding the conflicting lock; useful
        // for correlating with `/proc/<pid>/fd` to identify the owner.
        println!(
            "Conflicting {kind} lock held by PID {}: start={} len={}",
            flock.l_pid, flock.l_start, flock.l_len
        );
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
