/// TLPI §4.1 — open/read/write loop demonstrating basic file I/O.
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::{read, write};

const BUF_SIZE: usize = 4096;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} old-file new-file", args[0]);

    let src = open(&args[1], OFlags::RDONLY, Mode::empty())
        .with_context(|| format!("opening {}", args[1]))?;
    let dst = open(
        &args[2],
        OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {}", args[2]))?;

    let mut buf = [0u8; BUF_SIZE];
    loop {
        let n = read(src.as_fd(), &mut buf).context("read")?;
        if n == 0 {
            break;
        }
        let mut written = 0;
        while written < n {
            let w = write(dst.as_fd(), &buf[written..n]).context("write")?;
            written += w;
        }
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

