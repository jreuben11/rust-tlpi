/// TLPI §5.7 — Scatter/gather I/O with readv(2)/writev(2).
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::{IoSlice, IoSliceMut, readv, writev};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} file", args[0]);

    // Build content with writev: two separate buffers written atomically.
    {
        let fd = open(
            &args[1],
            OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
            Mode::from_bits_retain(0o644),
        )
        .context("open for write")?;
        let iov = [
            IoSlice::new(b"the quick "),
            IoSlice::new(b"brown fox\n"),
        ];
        let n = writev(fd.as_fd(), &iov).context("writev")?;
        println!("writev wrote {n} bytes");
    }

    // Read back with readv: scatter into three buffers.
    let fd = open(&args[1], OFlags::RDONLY, Mode::empty()).context("open for read")?;
    let mut buf1 = [0u8; 4];
    let mut buf2 = [0u8; 6];
    let mut buf3 = [0u8; 10];
    let mut iov = [
        IoSliceMut::new(&mut buf1),
        IoSliceMut::new(&mut buf2),
        IoSliceMut::new(&mut buf3),
    ];
    let n = readv(fd.as_fd(), &mut iov).context("readv")?;
    println!("readv read {n} bytes");
    println!("buf1={:?}", std::str::from_utf8(&buf1).unwrap_or("?"));
    println!("buf2={:?}", std::str::from_utf8(&buf2).unwrap_or("?"));
    println!("buf3={:?}", std::str::from_utf8(&buf3).unwrap_or("?"));

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

