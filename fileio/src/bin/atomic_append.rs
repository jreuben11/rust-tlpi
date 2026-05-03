/// TLPI §5.1 — `O_APPEND` atomicity across concurrent writers.
///
/// Usage: `atomic_append` file num-bytes [x]
///   Writes num-bytes individual 1-byte writes to file.
///   Without `x`: uses `O_APPEND` for atomic appends.
///   With `x`:    seeks to end before each write (non-atomic, racy).
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, seek};
use rustix::io::write;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 3 || args.len() == 4,
        "Usage: {} file num-bytes [x]",
        args[0]
    );

    let num_bytes: usize = args[2].parse().context("num-bytes must be an integer")?;
    let use_append = args.get(3).is_none_or(|s| s != "x");

    let flags = if use_append {
        OFlags::WRONLY | OFlags::APPEND | OFlags::CREATE
    } else {
        OFlags::WRONLY | OFlags::CREATE
    };
    let fd = open(&args[1], flags, Mode::from_bits_retain(0o644))
        .with_context(|| format!("opening {}", args[1]))?;

    for _ in 0..num_bytes {
        if !use_append {
            seek(fd.as_fd(), rustix::fs::SeekFrom::End(0)).context("lseek")?;
        }
        write(fd.as_fd(), b"x").context("write")?;
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

