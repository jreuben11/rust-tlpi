//! TLPI §15.4.6 — `umask(2)`: process file-creation mask.
//!
//! Every process has a umask: a set of permission bits that are automatically
//! *cleared* (masked off) from the `mode` argument of `open(2)`, `creat(2)`,
//! `mkdir(2)`, and similar syscalls at file creation time.
//!
//! For example, with umask `0022`, creating a file with mode `0666` results in
//! actual permissions `0644` (`0666 & ~0022`). This is a security default: even
//! if application code requests world-writable, the admin's umask prevents it.
//!
//! `umask(2)` is process-local, always succeeds, and returns the previous mask.
//! The mask is inherited across `fork` but not preserved across `exec` unless the
//! shell or init system sets it. Typical values: `022` (servers) or `002` (users).
//!
//! Key syscalls: `umask(2)`, `open(2)`, `stat(2)`.
//! Usage: `t_umask file octal-umask`
use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, stat};
use rustix::process::umask;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file octal-umask", args[0]);

    let path = &args[1];
    let mask_val = u32::from_str_radix(&args[2], 8)
        .with_context(|| format!("invalid octal umask {:?}", args[2]))?;

    // `umask(2)` atomically sets the new mask and returns the old one; there is no
    // separate "get" variant — you must set to read, then set back if needed.
    let old = umask(Mode::from_bits_retain(mask_val));
    println!("Old umask: {:04o}", old.bits());
    println!("New umask: {mask_val:04o}");

    // Request `0666` (rw-rw-rw-); the kernel will clear bits present in the umask,
    // so with umask `022` the result is `0644` (rw-r--r--).
    let fd = open(
        path,
        OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        Mode::from_bits_retain(0o666),
    )
    .with_context(|| format!("creating {path}"))?;
    drop(fd);

    let st = stat(path).with_context(|| format!("stat({path})"))?;
    // Mask off the file-type bits in `st_mode` to show just the permission nibbles.
    println!("Created {:?} with mode {:04o}", path, st.st_mode & 0o7777);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
