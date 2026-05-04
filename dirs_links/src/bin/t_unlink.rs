//! TLPI §18.3 — `unlink(2)` and hard link count (`t_unlink`).
//!
//! On Linux, a filename is just a "hard link" — a directory entry that associates a
//! name with an inode number. The inode's `st_nlink` field counts how many such
//! directory entries point to it. `link(2)` creates an additional hard link (another
//! name → same inode), incrementing `st_nlink`. `unlink(2)` removes one directory
//! entry, decrementing `st_nlink`. The kernel deallocates the inode (and frees the
//! file's disk blocks) only when `st_nlink` reaches zero AND no process has the file
//! open. This program demonstrates that lifecycle: create hard links then remove them
//! in reverse order, printing the link count after each step.
//!
//! Usage: `t_unlink source link1 [link2...]`
use anyhow::{Context, Result};
use rustix::fs::{link, stat, unlink};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() >= 3,
        "Usage: {} source link1 [link2...]",
        args[0]
    );

    let src = &args[1];
    for lnk in &args[2..] {
        // link(2): creates a new directory entry lnk pointing to the same inode as src.
        // Hard links cannot cross filesystem boundaries (different st_dev values)
        // because inode numbers are only unique within a single filesystem.
        link(src, lnk).with_context(|| format!("link({src}, {lnk})"))?;
        // stat src (not lnk) to read st_nlink; both names refer to the same inode
        // so the link count is visible from either name.
        let st = stat(src).with_context(|| format!("stat({src})"))?;
        println!("Created {lnk}: nlink={}", st.st_nlink);
    }

    // Remove links in reverse order to show the count decrementing step by step.
    for lnk in args[2..].iter().rev() {
        // unlink(2): removes the directory entry. If this was the last link and no
        // process has the file open, the inode and data blocks are freed immediately.
        unlink(lnk).with_context(|| format!("unlink({lnk})"))?;
        let st = stat(src).with_context(|| format!("stat({src})"))?;
        println!("Removed {lnk}: nlink={}", st.st_nlink);
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
