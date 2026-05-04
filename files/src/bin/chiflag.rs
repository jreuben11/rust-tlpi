//! TLPI §15.5 — Filesystem inode flags via `ioctl(FS_IOC_GETFLAGS/SETFLAGS)`.
//!
//! Linux ext2/3/4 (and some other filesystems) maintain a set of per-inode flags
//! beyond the standard POSIX permission bits. These are manipulated with two
//! filesystem-specific `ioctl` commands rather than `chmod`:
//!   - `FS_IOC_GETFLAGS`: reads the current flags into a `uint32_t`.
//!   - `FS_IOC_SETFLAGS`: writes a new set of flags.
//!
//! The **immutable flag** (`FS_IMMUTABLE_FL`, shown as `i` by `lsattr`) prevents
//! any modification to the file — even by root. The flag can only be set/cleared
//! with `CAP_LINUX_IMMUTABLE` (typically requires `sudo`).
//!
//! `rustix` exposes these ioctls as `ioctl_getflags`/`ioctl_setflags` with a
//! type-safe `IFlags` bitfield, avoiding raw `ioctl` numbers.
//!
//! Key syscalls: `open(2)`, `ioctl(FS_IOC_GETFLAGS)`, `ioctl(FS_IOC_SETFLAGS)`.
//! Usage: `chiflag file {+i|-i}`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{IFlags, Mode, OFlags, ioctl_getflags, ioctl_setflags, open};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file {{+i|-i}}", args[0]);

    let path = &args[1];
    let set = match args[2].as_str() {
        "+i" => true,
        "-i" => false,
        other => anyhow::bail!("unknown flag {other:?}; use +i or -i"),
    };

    // We only need `O_RDONLY` to call `FS_IOC_GETFLAGS`/`FS_IOC_SETFLAGS`; the kernel
    // checks `CAP_LINUX_IMMUTABLE` separately, not the open mode.
    let fd =
        open(path, OFlags::RDONLY, Mode::empty()).with_context(|| format!("opening {path}"))?;

    // Read the full set of inode flags so we can modify just the immutable bit.
    let mut flags = ioctl_getflags(fd.as_fd()).context("FS_IOC_GETFLAGS")?;
    println!("Current flags: {flags:?}");

    if set {
        flags |= IFlags::IMMUTABLE;
    } else {
        // Clear only the immutable bit; preserve all other flags unchanged.
        flags &= !IFlags::IMMUTABLE;
    }

    // Write the modified flags back; the kernel validates `CAP_LINUX_IMMUTABLE`.
    ioctl_setflags(fd.as_fd(), flags).context("FS_IOC_SETFLAGS")?;
    println!(
        "New flags:     {flags:?}  (immutable={})",
        flags.contains(IFlags::IMMUTABLE)
    );

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
