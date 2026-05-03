/// TLPI §15.5 — `ioctl(FS_IOC_GETFLAGS/SETFLAGS)`: immutable flag on ext2/3/4.
///
/// Usage: chiflag file {+i|-i}
///   +i: set immutable flag
///   -i: clear immutable flag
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

    let fd =
        open(path, OFlags::RDONLY, Mode::empty()).with_context(|| format!("opening {path}"))?;

    let mut flags = ioctl_getflags(fd.as_fd()).context("FS_IOC_GETFLAGS")?;
    println!("Current flags: {flags:?}");

    if set {
        flags |= IFlags::IMMUTABLE;
    } else {
        flags &= !IFlags::IMMUTABLE;
    }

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
