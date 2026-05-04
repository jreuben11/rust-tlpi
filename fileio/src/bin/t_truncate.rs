//! TLPI §5.8 — `truncate(2)` and `ftruncate(2)`: resizing files.
//!
//! Both syscalls set a file's size to an exact length:
//!   - If `length` < current size, the excess bytes are discarded.
//!   - If `length` > current size, the file is extended and the new space reads
//!     as NUL bytes (a hole on sparse-file-capable filesystems).
//!
//! `truncate(2)` operates by path and needs no open file descriptor, but requires
//! write permission on the file. `ftruncate(2)` operates on an already-open fd
//! (which must be open for writing), making it useful when you already have the fd.
//!
//! Key syscalls: `truncate(2)`, `ftruncate(2)`, `open(2)`.
//! Usage: `t_truncate file length`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use nix::unistd::truncate;
use rustix::fs::{Mode, OFlags, ftruncate, open};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file length", args[0]);
    let path = &args[1];
    let length: u64 = args[2]
        .parse()
        .context("length must be a non-negative integer")?;

    // `truncate(2)` takes a path and does not require an open fd; `nix` wraps it
    // because `rustix` omits it (path-based truncate is rarely the safer choice).
    truncate(path.as_str(), length.cast_signed())
        .with_context(|| format!("truncate({path}, {length})"))?;
    println!("truncate({path:?}, {length}) succeeded");

    // `ftruncate(2)` operates on an already-open fd opened for writing; it avoids
    // a TOCTOU race because the fd is a stable reference to the file's inode.
    let fd =
        open(path, OFlags::WRONLY, Mode::empty()).with_context(|| format!("opening {path}"))?;
    ftruncate(fd.as_fd(), length).with_context(|| format!("ftruncate({length})"))?;
    println!("ftruncate({length}) via fd succeeded");

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
