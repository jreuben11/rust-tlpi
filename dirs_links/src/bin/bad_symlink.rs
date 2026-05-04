//! TLPI §18.5 — dangling symlink behaviour (`bad_symlink`).
//!
//! A symlink is an inode of type `S_IFLNK` whose data block contains a path string.
//! The kernel follows symlinks transparently during pathname resolution — with one
//! exception: `lstat(2)` operates on the symlink inode itself rather than its target.
//! This program creates a symlink pointing at a non-existent target ("dangling" symlink)
//! to show that `stat(2)` fails with ENOENT (no target to stat) while `lstat(2)`
//! succeeds (the symlink inode itself exists). This distinction is crucial for tools
//! like `find -type l` which use `lstat` to detect symlinks without following them.
//!
//! Usage: `bad_symlink symlink-path target-path`
use anyhow::{Context, Result};
use rustix::fs::{lstat, stat, symlink};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 3,
        "Usage: {} symlink-path target-path",
        args[0]
    );

    let link = &args[1];
    let target = &args[2];

    // symlink(2): creates a new directory entry of type S_IFLNK. The target string
    // is stored as the symlink's data; it is NOT validated — the target need not exist.
    symlink(target, link).with_context(|| format!("symlink({target}, {link})"))?;
    println!("Created symlink {link} -> {target}");

    // stat(2): follows the symlink chain and stats the final target. Because the
    // target does not exist, this returns ENOENT (No such file or directory).
    match stat(link) {
        Ok(st) => println!("stat({link}): inode={}", st.st_ino),
        Err(e) => println!("stat({link}) failed (dangling): {e}"),
    }

    // lstat(2): does NOT follow the final symlink component; instead it returns
    // information about the symlink inode itself. This always succeeds as long as
    // the symlink directory entry exists, regardless of whether the target is valid.
    let st = lstat(link).with_context(|| format!("lstat({link})"))?;
    println!("lstat({link}) succeeded: inode={}", st.st_ino);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
