/// TLPI §55.3 — Byte-range locking helper (display current locks on a file).
///
/// Uses `F_GETLK` to query what lock (if any) would block a requested lock.
///
/// Usage: `region_locking` file {r|w} start length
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
