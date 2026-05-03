/// TLPI §5.3 — Race between open-then-check vs `O_EXCL` for exclusive file creation.
///
/// Demonstrates two processes racing; each tries the non-atomic "check then create"
/// approach, illustrating why `O_EXCL | O_CREAT` is the correct idiom.
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, stat};
use rustix::io::write;

fn exclusive_open_bad(path: &str) -> Result<()> {
    // Non-atomic: check existence, then create — TOCTOU race.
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
    // Atomic: O_EXCL | O_CREAT — fails if file already exists.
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
