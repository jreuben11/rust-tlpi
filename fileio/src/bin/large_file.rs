//! TLPI §5.10 — Large file support and sparse files.
//!
//! On 32-bit Linux, `off_t` is 32-bit, limiting file offsets to ±2 GiB. The
//! `_FILE_OFFSET_BITS=64` / `_LARGEFILE64_SOURCE` feature-test macros and `O_LARGEFILE`
//! flag were added to work around this. On 64-bit Linux (`x86_64`, `aarch64`, etc.)
//! `off_t` is always 64-bit and `O_LARGEFILE` is a no-op — Rust's `i64` offset in
//! `lseek(2)` wraps cleanly.
//!
//! Seeking past the end of a file and then writing creates a **sparse file**: the gap
//! between the old end and the new write position is a "hole" that occupies no disk
//! blocks but reads as zero bytes. This is how large database and VM disk images are
//! pre-allocated without actually consuming disk space.
//!
//! Key syscalls: `open(2)`, `lseek(2)`, `write(2)`, `stat(2)`.
//! Usage: `large_file file offset`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, seek, stat};
use rustix::io::write;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file offset", args[0]);

    let offset: i64 = args[2].parse().context("offset must be an integer")?;

    let fd = open(
        &args[1],
        OFlags::RDWR | OFlags::CREATE,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {}", args[1]))?;

    anyhow::ensure!(offset >= 0, "offset must be non-negative");
    // `SEEK_SET` moves the file offset to an absolute position; if that position is
    // beyond the current end-of-file, no data is written yet — the hole exists only
    // in the kernel's inode metadata until we actually write something.
    let pos = seek(
        fd.as_fd(),
        rustix::fs::SeekFrom::Start(offset.cast_unsigned()),
    )
    .context("lseek")?;
    println!("Seeked to offset {pos}");

    // Writing this single byte officially extends the file and creates the hole.
    write(fd.as_fd(), b"x").context("write")?;
    println!("Wrote 1 byte at offset {pos}");

    // `st_size` reflects the logical file size (offset + 1); `st_blocks` will be
    // much smaller because the hole occupies no actual disk blocks.
    let st = stat(&args[1]).context("stat")?;
    println!("File size: {} bytes", st.st_size);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
