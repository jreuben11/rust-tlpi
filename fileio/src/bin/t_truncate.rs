/// TLPI §5.8 — truncate(2) and ftruncate(2).
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use nix::unistd::truncate;
use rustix::fs::{Mode, OFlags, ftruncate, open};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 3,
        "Usage: {} file length",
        args[0]
    );
    let path = &args[1];
    let length: u64 = args[2].parse().context("length must be a non-negative integer")?;

    // truncate(2) by path — nix wraps this cleanly.
    truncate(path.as_str(), length.cast_signed()).with_context(|| format!("truncate({path}, {length})"))?;
    println!("truncate({path:?}, {length}) succeeded");

    // ftruncate(2) via an open fd.
    let fd = open(path, OFlags::WRONLY, Mode::empty())
        .with_context(|| format!("opening {path}"))?;
    ftruncate(fd.as_fd(), length).with_context(|| format!("ftruncate({length})"))?;
    println!("ftruncate({length}) via fd succeeded");

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

