//! TLPI §18.8 — `opendir(3)`/`readdir(3)`: list directory contents (`list_files`).
//!
//! On Linux, a directory is an inode whose data blocks contain a sequence of `dirent`
//! records mapping filenames to inode numbers. `opendir(3)` opens a directory stream
//! backed by the `getdents64(2)` syscall; `readdir(3)` returns one entry at a time.
//! Notably, `.` (current) and `..` (parent) are always returned as real entries —
//! they are hard links stored in the directory's data. The order of entries is
//! filesystem-dependent: ext4 uses hash-tree order, tmpfs uses creation order.
//! This program wraps the `rustix::fs::Dir` type (which calls `getdents64` internally)
//! to list all entries for each directory argument.
//!
//! Usage: `list_files [dir...]`
use anyhow::{Context, Result};
use rustix::fs::{Dir, Mode, OFlags, open};

fn list_dir(path: &str) -> Result<()> {
    // O_DIRECTORY causes open(2) to fail with ENOTDIR if path is not a directory,
    // avoiding a confusing error later when Dir::read_from tries to call getdents64.
    let fd = open(path, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty())
        .with_context(|| format!("opening directory {path}"))?;
    // Dir::read_from wraps the fd and issues getdents64(2) syscalls in batches,
    // returning one dirent at a time via the iterator.
    let dir = Dir::read_from(fd).with_context(|| format!("reading {path}"))?;
    for entry in dir {
        let entry = entry.with_context(|| format!("readdir({path})"))?;
        // file_name() returns the raw bytes from the dirent; to_string_lossy handles
        // filenames that are not valid UTF-8 by replacing invalid sequences with U+FFFD.
        println!("{}", entry.file_name().to_string_lossy());
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let paths: Vec<&str> = if args.len() > 1 {
        args[1..].iter().map(String::as_str).collect()
    } else {
        vec!["."]
    };
    for path in paths {
        println!("{path}:");
        list_dir(path)?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
