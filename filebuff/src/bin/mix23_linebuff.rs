//! TLPI §13 — line-buffered stdio interaction.
//!
//! Demonstrates the difference between `BufWriter` (fully buffered, flush on drop or
//! explicit call) and `LineWriter` (line-buffered: auto-flushes on every `'\n'`).
//!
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
        bw.write_all(b"BufWriter: partial line (not yet on disk)\n")
            .context("bw write1")?;
        println!("BufWriter: wrote line but not flushed yet");
        bw.flush().context("bw flush")?;
        println!("BufWriter: explicit flush — now on disk");
    }

    // --- LineWriter: auto-flushes when a newline is written ---
    {
        let f = std::fs::File::create(path).with_context(|| format!("create {path}"))?;
        let mut lw = LineWriter::new(f);

        lw.write_all(b"LineWriter: no newline yet").context("lw write1")?;
        println!("LineWriter: wrote partial line — not yet flushed");

        lw.write_all(b"\n").context("lw newline")?;
        println!("LineWriter: wrote newline — auto-flushed");

        lw.write_all(b"LineWriter: another line\n").context("lw write2")?;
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
