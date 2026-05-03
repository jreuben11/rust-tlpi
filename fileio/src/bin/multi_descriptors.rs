/// TLPI §5.4 — Shared file offset between duplicated file descriptors.
///
/// Opens a file twice and shows that dup'd fds share a file offset while
/// independently-opened fds have separate offsets.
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

    // Open the same file twice — two independent fds, each with their own offset.
    let fd1 = open(&args[1], OFlags::RDONLY, Mode::empty()).context("open fd1")?;
    let fd2 = open(&args[1], OFlags::RDONLY, Mode::empty()).context("open fd2")?;
    // Duplicate fd1 — fd3 shares fd1's file table entry (and thus file offset).
    let fd3 = rustix::io::dup(fd1.as_fd()).context("dup")?;

    let mut buf = [0u8; 4];

    // Read 3 bytes via fd1 — advances fd1's offset (and fd3's).
    let n = read(fd1.as_fd(), &mut buf[..3]).context("read fd1")?;
    println!(
        "fd1 read  {n} bytes: {:?}",
        std::str::from_utf8(&buf[..n]).unwrap_or("?")
    );

    // Read 3 bytes via fd2 — independent offset, still at 0.
    let n = read(fd2.as_fd(), &mut buf[..3]).context("read fd2")?;
    println!(
        "fd2 read  {n} bytes: {:?}",
        std::str::from_utf8(&buf[..n]).unwrap_or("?")
    );

    // Read 3 bytes via fd3 — shares offset with fd1 (now at 3).
    let n = read(fd3.as_fd(), &mut buf[..3]).context("read fd3")?;
    println!(
        "fd3 read  {n} bytes: {:?}",
        std::str::from_utf8(&buf[..n]).unwrap_or("?")
    );

    // Show current offsets.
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
