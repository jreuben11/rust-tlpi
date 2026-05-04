//! TLPI §4.1 — Basic file I/O: `open`, `read`, `write`, `close`.
//!
//! This is the simplest possible file copier, mirroring the C example in TLPI §4.
//! It opens the source read-only and the destination write-only (creating or truncating
//! it), then loops calling `read(2)` into a 4096-byte buffer and writing every byte out.
//!
//! The inner write loop guards against short writes: `write(2)` may return fewer bytes
//! than requested if the kernel's write buffer is temporarily full, so we keep writing
//! until all bytes from the last read have been dispatched.
//!
//! Key syscalls: `open(2)`, `read(2)`, `write(2)`, `close(2)` (implicit on drop).
//! Usage: `copy old-file new-file`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::{read, write};

const BUF_SIZE: usize = 4096;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} old-file new-file", args[0]);

    // `OFlags::RDONLY` corresponds to `O_RDONLY`; no mode bits are needed because
    // we are not creating a new file.
    let src = open(&args[1], OFlags::RDONLY, Mode::empty())
        .with_context(|| format!("opening {}", args[1]))?;
    // `O_TRUNC` zeroes any existing destination file; `O_CREATE` creates it if absent.
    // Mode `0o644` sets the inode permission bits (subject to the process umask).
    let dst = open(
        &args[2],
        OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {}", args[2]))?;

    let mut buf = [0u8; BUF_SIZE];
    loop {
        let n = read(src.as_fd(), &mut buf).context("read")?;
        // `read(2)` returns 0 at end-of-file; any positive value is a valid read.
        if n == 0 {
            break;
        }
        let mut written = 0;
        // Guard against short writes: `write(2)` may return less than `n`.
        while written < n {
            let w = write(dst.as_fd(), &buf[written..n]).context("write")?;
            written += w;
        }
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
