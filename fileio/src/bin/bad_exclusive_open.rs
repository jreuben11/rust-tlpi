//! TLPI §5.3 — TOCTOU race in exclusive file creation, and the `O_EXCL` fix.
//!
//! A common but broken pattern for exclusive file creation is: check whether the file
//! exists with `stat(2)`, and if not, create it with `open(2)`. Between the `stat` and
//! the `open` another process can create the same file — a classic Time-Of-Check /
//! Time-Of-Use (TOCTOU) race that lets two processes both "win" the exclusive creation.
//!
//! The correct solution is `O_CREAT | O_EXCL`: the kernel performs the existence check
//! and the creation as a single atomic operation. If the file already exists, `open(2)`
//! fails with `EEXIST` and no race is possible.
//!
//! Run two instances of `bad` mode simultaneously on the same file to observe the race;
//! run two instances of `good` mode to confirm only one succeeds.
//!
//! Key syscalls: `stat(2)`, `open(2)` with `O_CREAT | O_EXCL`.
//! Usage: `bad_exclusive_open {bad|good} filename`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, stat};
use rustix::io::write;

fn exclusive_open_bad(path: &str) -> Result<()> {
    // Non-atomic check: `stat(2)` succeeds iff the file exists.
    // Between this check and the `open` below, another process can create the file —
    // both processes then open it without error, defeating "exclusive" creation.
    if stat(path).is_ok() {
        anyhow::bail!("{path}: file already exists (non-atomic check)");
    }
    let fd = open(
        path,
        OFlags::WRONLY | OFlags::CREATE,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {path}"))?;
    write(
        fd.as_fd(),
        format!("pid={}\n", std::process::id()).as_bytes(),
    )
    .context("write")?;
    Ok(())
}

fn exclusive_open_good(path: &str) -> Result<()> {
    // `O_EXCL | O_CREAT` is an atomic test-and-create: the kernel checks existence
    // and creates the file in one indivisible step. If the file already exists,
    // `open(2)` returns `EEXIST` immediately — no window for a race.
    let fd = open(
        path,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("{path}: O_EXCL open failed"))?;
    write(
        fd.as_fd(),
        format!("pid={}\n", std::process::id()).as_bytes(),
    )
    .context("write")?;
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} {{bad|good}} filename", args[0]);

    match args[1].as_str() {
        "bad" => exclusive_open_bad(&args[2]),
        "good" => exclusive_open_good(&args[2]),
        other => anyhow::bail!("unknown mode {other:?}; use 'bad' or 'good'"),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
