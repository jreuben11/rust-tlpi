/// TLPI §5.10 — Large file support.
///
/// On 64-bit Linux with Rust, `off_t` is always 64-bit — `O_LARGEFILE` is implicit.
/// This binary demonstrates seeking past 2 GiB and writing a byte at a large offset.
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
    let pos = seek(
        fd.as_fd(),
        rustix::fs::SeekFrom::Start(offset.cast_unsigned()),
    )
    .context("lseek")?;
    println!("Seeked to offset {pos}");

    write(fd.as_fd(), b"x").context("write")?;
    println!("Wrote 1 byte at offset {pos}");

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
