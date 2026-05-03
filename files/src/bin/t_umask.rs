/// TLPI §15.4.6 — umask(2) effect on file creation.
use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, stat};
use rustix::process::umask;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file octal-umask", args[0]);

    let path = &args[1];
    let mask_val = u32::from_str_radix(&args[2], 8)
        .with_context(|| format!("invalid octal umask {:?}", args[2]))?;

    let old = umask(Mode::from_bits_retain(mask_val));
    println!("Old umask: {:04o}", old.bits());
    println!("New umask: {mask_val:04o}");

    // Create file with wide-open permissions — umask will mask them.
    let fd = open(
        path,
        OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        Mode::from_bits_retain(0o666),
    )
    .with_context(|| format!("creating {path}"))?;
    drop(fd);

    let st = stat(path).with_context(|| format!("stat({path})"))?;
    println!("Created {:?} with mode {:04o}", path, st.st_mode & 0o7777);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
