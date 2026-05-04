//! TLPI §13 — Hazard of mixing buffered and unbuffered I/O on the same file descriptor.
//!
//! `BufReader` wraps a file descriptor and reads data from the kernel in large chunks
//! (the internal buffer capacity), advancing the underlying fd offset by the whole chunk
//! even when the caller only consumes a few bytes. If you then make a raw `read(2)` call
//! on the same fd (via `rustix`), you skip over the data that `BufReader` has already
//! read into its buffer — those bytes are effectively lost to the raw reader.
//!
//! This is why the C standard warns against mixing `fread`/`fwrite` with `read`/`write`
//! on the same file description. The same hazard exists in Rust when using `BufReader`
//! alongside direct `rustix` or `libc` I/O on the same underlying fd.
//!
//! Key syscalls: `read(2)`, `lseek(2)` (used to observe the fd offset).
//! Usage: `mix23io <file>`
use std::io::{BufReader, Read as _};
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} file", args[0]);

    let file = std::fs::File::open(&args[1]).with_context(|| format!("open {}", args[1]))?;
    // Capacity of 20: on the first `read_exact`, `BufReader` issues a single `read(2)`
    // for up to 20 bytes and stores them internally, even though we asked for only 6.
    let mut reader = BufReader::with_capacity(20, file);

    let mut chunk = [0u8; 6];
    reader
        .read_exact(&mut chunk)
        .context("BufReader read_exact")?;
    println!(
        "BufReader read (6 bytes):        {:?}",
        String::from_utf8_lossy(&chunk)
    );

    // `lseek(SEEK_CUR, 0)` tells us the kernel's current file offset — which is at
    // the end of BufReader's 20-byte fill, not at byte 6 where our logical cursor is.
    let fd_pos = rustix::fs::seek(reader.get_ref().as_fd(), rustix::fs::SeekFrom::Current(0))
        .context("lseek")?;
    println!("Underlying fd offset after BufReader read: {fd_pos}");

    // A raw `read(2)` starts from the kernel fd offset (e.g. byte 20), completely
    // bypassing the 14 bytes that BufReader already buffered — those bytes are skipped.
    let mut raw = [0u8; 6];
    let n = rustix::io::read(reader.get_ref().as_fd(), &mut raw).context("raw read")?;
    println!(
        "Raw fd read  (6 bytes, skips buffered region): {:?}",
        String::from_utf8_lossy(&raw[..n])
    );

    // BufReader's internal buffer still holds bytes 6–19; this second read serves
    // from that stale buffer without touching the kernel — demonstrating the overlap.
    let mut buf2 = [0u8; 6];
    let n2 = reader.read(&mut buf2).context("BufReader second read")?;
    println!(
        "BufReader second read (from buffer): {:?}",
        String::from_utf8_lossy(&buf2[..n2])
    );

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn test_bufreader_reads_ahead_of_raw_fd() {
        // Write 40 bytes of known data.
        let dir = tempdir().unwrap();
        let path = dir.path().join("testfile");
        std::fs::write(&path, b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcd").unwrap();

        let file = std::fs::File::open(&path).unwrap();
        // capacity=20: BufReader reads a 20-byte chunk on the first fill.
        let mut reader = BufReader::with_capacity(20, file);

        let mut first = [0u8; 6];
        reader.read_exact(&mut first).unwrap();
        assert_eq!(&first, b"ABCDEF");

        // fd offset should be 20 (BufReader read a full 20-byte buffer).
        let fd_pos =
            rustix::fs::seek(reader.get_ref().as_fd(), rustix::fs::SeekFrom::Current(0)).unwrap();
        assert_eq!(
            fd_pos, 20,
            "fd offset should be at end of BufReader's initial buffer"
        );

        // Raw read sees bytes 20-25 (the region *after* BufReader's buffer).
        let mut raw = [0u8; 6];
        let n = rustix::io::read(reader.get_ref().as_fd(), &mut raw).unwrap();
        assert_eq!(&raw[..n], b"UVWXYZ");

        // BufReader's buffer still holds bytes 6-19; next read serves those.
        let mut buffered = [0u8; 6];
        let n2 = reader.read(&mut buffered).unwrap();
        assert_eq!(&buffered[..n2], b"GHIJKL");
    }
}
