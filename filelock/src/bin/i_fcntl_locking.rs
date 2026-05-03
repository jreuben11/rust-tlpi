/// TLPI §55.3 — `fcntl(2)` `F_SETLK`/`F_SETLKW` POSIX record locking.
///
/// Usage: `i_fcntl_locking` file {r|w|u} start length [wait]
///   r = read (shared) lock, w = write (exclusive) lock, u = unlock
///   wait = use `F_SETLKW` (blocking)
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use nix::fcntl::{FcntlArg, fcntl};
use rustix::fs::{Mode, OFlags, open};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() >= 5,
        "Usage: {} file {{r|w|u}} start length [wait]",
        args[0]
    );

    let path = &args[1];
    let lock_type = args[2].as_str();
    let start: i64 = args[3].parse().context("start must be an integer")?;
    let length: i64 = args[4].parse().context("length must be an integer")?;
    let wait = args.get(5).is_some_and(|s| s == "wait");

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
        l_whence: libc::SEEK_SET as i16,
        l_start: start,
        l_len: length,
        l_pid: 0,
    };

    let cmd = if wait {
        FcntlArg::F_SETLKW(&flock)
    } else {
        FcntlArg::F_SETLK(&flock)
    };
    fcntl(fd.as_raw_fd(), cmd).context("fcntl F_SETLK")?;

    let label = match lock_type {
        "r" => "read",
        "w" => "write",
        _ => "unlock",
    };
    println!(
        "PID {} {label} lock: start={start} len={length} on {path:?} — press Enter to release",
        std::process::id()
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
