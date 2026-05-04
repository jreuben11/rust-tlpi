//! TLPI §5.1 — `O_APPEND` atomicity across concurrent writers.
//!
//! When two processes both try to append to the same file using the non-atomic
//! seek-then-write idiom (`lseek(SEEK_END)` + `write`), they can interleave and
//! corrupt each other's output: process A seeks to offset N, gets preempted, process B
//! also seeks to N, writes its byte, then A writes at N too — one byte is lost.
//!
//! `O_APPEND` solves this by making the seek-to-end and write atomic at the kernel
//! level: the file offset is moved to the current end *inside* the same atomic
//! operation that appends the data, so concurrent appenders never race.
//!
//! Run two instances with `x` (racy mode) on the same file and compare the resulting
//! file size with `num-bytes * 2` to observe data loss.
//!
//! Key syscalls: `open(2)` with `O_APPEND`, `lseek(2)`, `write(2)`.
//! Usage: `atomic_append file num-bytes [x]`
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

    // `O_APPEND` causes each `write(2)` to atomically extend the file; the kernel
    // updates the file offset to the current end *before* writing, with no gap
    // for another process to interleave. Without `O_APPEND` we must seek manually,
    // which introduces a TOCTOU race between the seek and the write.
    let flags = if use_append {
        OFlags::WRONLY | OFlags::APPEND | OFlags::CREATE
    } else {
        OFlags::WRONLY | OFlags::CREATE
    };
    let fd = open(&args[1], flags, Mode::from_bits_retain(0o644))
        .with_context(|| format!("opening {}", args[1]))?;

    for _ in 0..num_bytes {
        if !use_append {
            // Non-atomic: seek to end, then write — another process can write
            // between these two steps, causing data loss.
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
