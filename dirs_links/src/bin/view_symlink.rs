//! TLPI §18.5 — `readlink(2)` and `lstat(2)` on symlinks (`view_symlink`).
//!
//! `readlink(2)` is the only way to read the target string stored inside a symlink
//! inode without following it. Unlike `stat`, `open`, or `access`, `readlink` never
//! resolves the link — it always returns the raw path stored in the symlink's data.
//! Combined with `lstat(2)` (which also does not follow the final pathname component),
//! this lets user-space tools inspect symlinks as objects rather than as transparent
//! aliases. This program prints the target and inode number of each symlink passed on
//! the command line, demonstrating both calls and the difference in inode numbers
//! between the symlink itself and (if it exists) its target.
//!
//! Usage: `view_symlink symlink...`
use anyhow::{Context, Result};
use rustix::fs::lstat;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} symlink...", args[0]);

    for path in &args[1..] {
        // std::fs::read_link calls readlink(2) under the hood. It returns the raw
        // target string without any normalisation or resolution. On Linux, readlink
        // fills a caller-supplied buffer; std wraps this with buffer-size management.
        let target = std::fs::read_link(path).with_context(|| format!("readlink({path})"))?;
        // lstat(2): returns metadata about the symlink inode itself (st_ino, st_size
        // which equals the byte length of the target path, st_mode with S_IFLNK type).
        let st = lstat(path).with_context(|| format!("lstat({path})"))?;
        println!("{path} -> {} (inode {})", target.display(), st.st_ino);
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
