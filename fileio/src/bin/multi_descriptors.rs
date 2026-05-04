//! TLPI §5.4 — File descriptors, file descriptions, and shared file offsets.
//!
//! Linux keeps a three-level indirection: file descriptor table (per-process) →
//! open file description (kernel, reference-counted) → inode.
//!
//! When a file descriptor is duplicated with `dup(2)` (or `dup2`, `fcntl F_DUPFD`,
//! or inherited across `fork`), the new descriptor points to the *same* open file
//! description as the original. Because the file offset lives in the open file
//! description, both descriptors share it: reading through one advances the
//! position seen by the other.
//!
//! Two independent `open(2)` calls on the same path produce *separate* file
//! descriptions and therefore separate, independent offsets.
//!
//! Key syscalls: `open(2)`, `dup(2)`, `read(2)`, `lseek(2)`.
//! Usage: `multi_descriptors file`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, seek};
use rustix::io::{read, write};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} file", args[0]);

    // Write initial content.
    {
        let fd = open(
            &args[1],
            OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
            Mode::from_bits_retain(0o644),
        )
        .context("creating file")?;
        write(fd.as_fd(), b"Hello, World!\n").context("write")?;
    }

    // Two separate `open(2)` calls → two independent open file descriptions → two
    // independent file offsets, even though both point to the same on-disk file.
    let fd1 = open(&args[1], OFlags::RDONLY, Mode::empty()).context("open fd1")?;
    let fd2 = open(&args[1], OFlags::RDONLY, Mode::empty()).context("open fd2")?;
    // `dup(2)` creates a new fd number but shares the *same* open file description;
    // fd3 and fd1 therefore share one file offset.
    let fd3 = rustix::io::dup(fd1.as_fd()).context("dup")?;

    let mut buf = [0u8; 4];

    // Reading via fd1 advances the shared description's offset to 3.
    let n = read(fd1.as_fd(), &mut buf[..3]).context("read fd1")?;
    println!(
        "fd1 read  {n} bytes: {:?}",
        std::str::from_utf8(&buf[..n]).unwrap_or("?")
    );

    // fd2 was opened independently, so its offset is still 0 — reads from byte 0.
    let n = read(fd2.as_fd(), &mut buf[..3]).context("read fd2")?;
    println!(
        "fd2 read  {n} bytes: {:?}",
        std::str::from_utf8(&buf[..n]).unwrap_or("?")
    );

    // fd3 shares fd1's description; its offset is 3, so it reads from byte 3.
    let n = read(fd3.as_fd(), &mut buf[..3]).context("read fd3")?;
    println!(
        "fd3 read  {n} bytes: {:?}",
        std::str::from_utf8(&buf[..n]).unwrap_or("?")
    );

    // `lseek(SEEK_CUR, 0)` is a "tell" — returns the current offset without moving it.
    let off1 = seek(fd1.as_fd(), rustix::fs::SeekFrom::Current(0)).context("tell fd1")?;
    let off2 = seek(fd2.as_fd(), rustix::fs::SeekFrom::Current(0)).context("tell fd2")?;
    let off3 = seek(fd3.as_fd(), rustix::fs::SeekFrom::Current(0)).context("tell fd3")?;
    println!("fd1 offset={off1}, fd2 offset={off2}, fd3 offset={off3}");
    println!("fd1 and fd3 share the same offset: {}", off1 == off3);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
