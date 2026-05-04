//! TLPI §13.7 — Effect of write buffer size on I/O throughput.
//!
//! Each `write(2)` syscall carries non-trivial overhead (kernel trap, scheduler
//! interaction, buffer management). Writing many small chunks is therefore far
//! slower than writing fewer large chunks even when the total byte count is the
//! same. This program benchmarks the effect by writing `num-bytes` to `file`
//! in chunks of `buf-size` bytes, timing the entire sequence.
//!
//! Key syscalls: `open(2)`, `write(2)`.
//! Usage: `write_bytes file num-bytes buf-size`
use std::os::fd::AsFd as _;
use std::time::Instant;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::write;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 4,
        "Usage: {} file num-bytes buf-size",
        args[0]
    );

    let total: usize = args[2].parse().context("num-bytes must be positive")?;
    let buf_size: usize = args[3].parse().context("buf-size must be positive")?;
    anyhow::ensure!(buf_size > 0, "buf-size must be > 0");

    // `O_TRUNC` zeroes any existing file contents; combined with `O_CREATE` this
    // always gives us a fresh, empty file to write into.
    let fd = open(
        &args[1],
        OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {}", args[1]))?;

    let buf = vec![b'a'; buf_size];
    let mut written = 0usize;
    let start = Instant::now();

    while written < total {
        let chunk = (total - written).min(buf_size);
        let mut offset = 0;
        // Inner loop handles short writes: `write(2)` is permitted to write fewer
        // bytes than requested (e.g. when the kernel buffer is momentarily full).
        while offset < chunk {
            let n = write(fd.as_fd(), &buf[offset..chunk]).context("write")?;
            offset += n;
        }
        written += chunk;
    }

    let elapsed = start.elapsed();
    #[allow(clippy::cast_precision_loss)] // intentional: benchmark display only
    let bps = total as f64 / elapsed.as_secs_f64();
    println!(
        "Wrote {total} bytes in chunks of {buf_size}: {:.3}s ({bps:.0} B/s)",
        elapsed.as_secs_f64(),
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
