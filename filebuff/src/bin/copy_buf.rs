//! TLPI §13 — Buffered vs unbuffered file copy.
//!
//! Contrasts two copy strategies to show the effect of userspace I/O buffering:
//!   - **`buf` mode**: wraps `std::fs::File` in `BufReader`/`BufWriter`, accumulating data
//!     in a userspace buffer and issuing fewer, larger `read`/`write` syscalls.
//!   - **`raw` mode**: calls `rustix::io::read`/`write` directly, incurring one syscall per
//!     4096-byte chunk — illustrating the overhead that stdio buffering avoids.
//!
//! Key syscalls: `open(2)`, `read(2)`, `write(2)`.
//! Usage: `copy_buf src dst [buf|raw]`
use std::io::{BufRead as _, BufReader, BufWriter, Write as _};
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::{read, write};

fn copy_buffered(src: &str, dst: &str) -> Result<u64> {
    let src_file = std::fs::File::open(src).with_context(|| format!("open {src}"))?;
    let dst_file = std::fs::File::create(dst).with_context(|| format!("create {dst}"))?;
    let mut reader = BufReader::new(src_file);
    // BufWriter accumulates writes in an 8 KiB userspace buffer; the underlying
    // `write(2)` syscall fires only when the buffer is full or on flush/drop.
    let mut writer = BufWriter::new(dst_file);
    let mut total = 0u64;
    loop {
        // `fill_buf` returns the internal buffer slice without copying; we read
        // directly from it and only advance the cursor with `consume`.
        let buf = reader.fill_buf().context("fill_buf")?;
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        writer.write_all(buf).context("write_all")?;
        // Tell BufReader how many bytes we consumed so it advances the fd offset.
        reader.consume(n);
        total += n as u64;
    }
    Ok(total)
}

fn copy_raw(src: &str, dst: &str) -> Result<u64> {
    let src_fd = open(src, OFlags::RDONLY, Mode::empty()).with_context(|| format!("open {src}"))?;
    // `O_TRUNC` truncates an existing file to zero length on open — equivalent to
    // what `File::create` does, but using the raw syscall interface.
    let dst_fd = open(
        dst,
        OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("open {dst}"))?;
    let mut buf = [0u8; 4096];
    let mut total = 0u64;
    loop {
        let n = read(src_fd.as_fd(), &mut buf).context("read")?;
        // A return value of 0 from `read(2)` signals end-of-file.
        if n == 0 {
            break;
        }
        let mut written = 0;
        // `write(2)` may write fewer bytes than requested (short write), so we
        // loop until all bytes have been written to the destination.
        while written < n {
            written += write(dst_fd.as_fd(), &buf[written..n]).context("write")?;
        }
        total += n as u64;
    }
    Ok(total)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 3 || args.len() == 4,
        "Usage: {} src dst [buf|raw]",
        args[0]
    );
    let mode = args.get(3).map_or("buf", String::as_str);
    let bytes = match mode {
        "buf" => copy_buffered(&args[1], &args[2])?,
        "raw" => copy_raw(&args[1], &args[2])?,
        other => anyhow::bail!("unknown mode {other:?}; use 'buf' or 'raw'"),
    };
    println!("Copied {bytes} bytes ({mode})");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
