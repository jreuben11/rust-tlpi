//! TLPI §13 — mixing buffered (`BufReader`) and unbuffered (`rustix`) reads on the same fd.
//!
//! Opens a file with both a `BufReader` and a raw fd handle, then shows that `BufReader`
//! reads ahead, so a raw `rustix::io::read` call sees data at an offset past the internal
//! buffer rather than at the logical read position.
//!
//! Usage: `mix23io <file>`
use std::io::{BufReader, Read as _};
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} file", args[0]);

    let file = std::fs::File::open(&args[1]).with_context(|| format!("open {}", args[1]))?;
    let mut reader = BufReader::with_capacity(20, file);

    let mut chunk = [0u8; 6];
    reader.read_exact(&mut chunk).context("BufReader read_exact")?;
    println!(
        "BufReader read (6 bytes):        {:?}",
        String::from_utf8_lossy(&chunk)
    );

    // BufReader may have consumed far more than 6 bytes from the fd.
    let fd_pos =
        rustix::fs::seek(reader.get_ref().as_fd(), rustix::fs::SeekFrom::Current(0))
            .context("lseek")?;
    println!("Underlying fd offset after BufReader read: {fd_pos}");

    // Raw read skips to wherever the kernel fd position is — past BufReader's buffer.
    let mut raw = [0u8; 6];
    let n = rustix::io::read(reader.get_ref().as_fd(), &mut raw).context("raw read")?;
    println!(
        "Raw fd read  (6 bytes, skips buffered region): {:?}",
        String::from_utf8_lossy(&raw[..n])
    );

    // BufReader still serves from its internal buffer — overlap with raw read above.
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
            rustix::fs::seek(reader.get_ref().as_fd(), rustix::fs::SeekFrom::Current(0))
                .unwrap();
        assert_eq!(fd_pos, 20, "fd offset should be at end of BufReader's initial buffer");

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
