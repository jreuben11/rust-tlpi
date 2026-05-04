//! TLPI §13 — Line-buffered vs fully-buffered stdio.
//!
//! The C `stdio` library supports three buffering modes: unbuffered, fully buffered,
//! and line-buffered. Rust's `std::io` exposes the same concepts via `BufWriter`
//! (fully buffered) and `LineWriter` (line-buffered).
//!
//! Key insight: with `BufWriter` nothing reaches the kernel until the internal
//! buffer fills or you call `flush()` (or it is dropped). `LineWriter` auto-flushes
//! on every newline character, which is the behavior of `stdout` when connected to a
//! terminal — ensuring prompts appear before the program blocks on input.
//!
//! Key syscalls: `write(2)`, `fsync(2)` (implicit in flush).
//! Usage: `mix23_linebuff <file>`
use std::io::{BufWriter, LineWriter, Write as _};

use anyhow::{Context, Result};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} file", args[0]);
    let path = &args[1];

    // --- BufWriter: fully buffered, nothing reaches disk until flush/drop ---
    {
        let f = std::fs::File::create(path).with_context(|| format!("create {path}"))?;
        let mut bw = BufWriter::new(f);
        // `write_all` feeds data into the 8 KiB internal buffer; no `write(2)` yet.
        bw.write_all(b"BufWriter: partial line (not yet on disk)\n")
            .context("bw write1")?;
        println!("BufWriter: wrote line but not flushed yet");
        // Explicit `flush()` drains the buffer with a single `write(2)` syscall.
        bw.flush().context("bw flush")?;
        println!("BufWriter: explicit flush — now on disk");
        // Dropping `bw` here also flushes, but an explicit flush lets us handle errors.
    }

    // --- LineWriter: auto-flushes when a newline is written ---
    {
        let f = std::fs::File::create(path).with_context(|| format!("create {path}"))?;
        let mut lw = LineWriter::new(f);

        // No newline → stays in the LineWriter's internal buffer; no syscall yet.
        lw.write_all(b"LineWriter: no newline yet")
            .context("lw write1")?;
        println!("LineWriter: wrote partial line — not yet flushed");

        // Writing a `\n` triggers an implicit flush of all pending data in one syscall.
        lw.write_all(b"\n").context("lw newline")?;
        println!("LineWriter: wrote newline — auto-flushed");

        // A write that includes a newline is flushed atomically together with any
        // preceding buffered bytes.
        lw.write_all(b"LineWriter: another line\n")
            .context("lw write2")?;
        println!("LineWriter: second complete line — also auto-flushed");
    }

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
    use std::io::{BufWriter, LineWriter, Read as _, Write as _};

    use tempfile::NamedTempFile;

    #[test]
    fn test_bufwriter_holds_data_until_flush() {
        let f = NamedTempFile::new().unwrap();
        let path = f.path().to_path_buf();

        let file = std::fs::File::create(&path).unwrap();
        let mut bw = BufWriter::new(file);
        bw.write_all(b"buffered\n").unwrap();

        // Before flush the write reader sees nothing (BufWriter holds it).
        let mut content = String::new();
        std::fs::File::open(&path)
            .unwrap()
            .read_to_string(&mut content)
            .unwrap();
        assert!(content.is_empty(), "BufWriter should not have flushed yet");

        bw.flush().unwrap();

        content.clear();
        std::fs::File::open(&path)
            .unwrap()
            .read_to_string(&mut content)
            .unwrap();
        assert_eq!(content, "buffered\n");
    }

    #[test]
    fn test_linewriter_flushes_on_newline() {
        let f = NamedTempFile::new().unwrap();
        let path = f.path().to_path_buf();

        let file = std::fs::File::create(&path).unwrap();
        let mut lw = LineWriter::new(file);

        // Write a complete line — LineWriter flushes automatically.
        lw.write_all(b"hello\n").unwrap();

        let mut content = String::new();
        std::fs::File::open(&path)
            .unwrap()
            .read_to_string(&mut content)
            .unwrap();
        assert_eq!(content, "hello\n", "LineWriter should flush on newline");
    }
}
