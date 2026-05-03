/// TLPI §55.6 — PID file with `F_SETLK` exclusive lock (fail-fast).
///
/// Creates (or opens) a PID file and acquires a whole-file `F_WRLCK`.
/// A second instance fails immediately — the process is already running.
///
/// Usage: `create_pid_file` pidfile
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
        l_type: libc::F_WRLCK as i16,
        l_whence: libc::SEEK_SET as i16,
        l_start: 0,
        l_len: 0,
        l_pid: 0,
    };
    fcntl(fd.as_raw_fd(), FcntlArg::F_SETLK(&flock))
        .context("F_SETLK: another instance already running?")?;

    ftruncate(fd.as_fd(), 0).context("ftruncate")?;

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
