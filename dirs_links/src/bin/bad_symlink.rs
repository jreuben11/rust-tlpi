/// TLPI §18.5 — Dangling symlink behaviour.
///
/// Creates a symlink to a non-existent target and demonstrates that
/// lstat succeeds (symlink exists) while stat fails (target missing).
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

    symlink(target, link).with_context(|| format!("symlink({target}, {link})"))?;
    println!("Created symlink {link} -> {target}");

    match stat(link) {
        Ok(st) => println!("stat({link}): inode={}", st.st_ino),
        Err(e) => println!("stat({link}) failed (dangling): {e}"),
    }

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
