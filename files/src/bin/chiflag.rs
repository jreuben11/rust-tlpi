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

/// Parse `+i` → `true` (set immutable) or `-i` → `false` (clear).
fn parse_flag_arg(s: &str) -> Result<bool> {
    match s {
        "+i" => Ok(true),
        "-i" => Ok(false),
        other => anyhow::bail!("unknown flag {other:?}; use +i or -i"),
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file {{+i|-i}}", args[0]);

    let path = &args[1];
    let set = parse_flag_arg(&args[2])?;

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

#[cfg(test)]
mod tests {
    use super::parse_flag_arg;

    #[test]
    fn test_parse_flag_arg_set() {
        assert!(parse_flag_arg("+i").unwrap());
    }

    #[test]
    fn test_parse_flag_arg_clear() {
        assert!(!parse_flag_arg("-i").unwrap());
    }

    #[test]
    fn test_parse_flag_arg_invalid_returns_error() {
        assert!(parse_flag_arg("x").is_err());
        assert!(parse_flag_arg("").is_err());
        assert!(parse_flag_arg("+x").is_err());
    }

    #[test]
    fn test_ioctl_getflags_on_tempfile() {
        use std::os::fd::AsFd as _;

        use rustix::fs::{IFlags, Mode, OFlags, ioctl_getflags, open};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test_flags");
        std::fs::write(&path, b"").unwrap();

        let fd = open(&path, OFlags::RDONLY, Mode::empty()).unwrap();
        let flags = ioctl_getflags(fd.as_fd()).unwrap();
        // Regular tempfiles should not have the immutable flag set.
        assert!(!flags.contains(IFlags::IMMUTABLE));
    }

    #[test]
    fn test_ioctl_setflags_immutable_requires_cap() {
        use std::os::fd::AsFd as _;

        use caps::{CapSet, Capability};
        use rustix::fs::{IFlags, Mode, OFlags, ioctl_getflags, ioctl_setflags, open};

        let has_cap = caps::has_cap(None, CapSet::Effective, Capability::CAP_LINUX_IMMUTABLE)
            .unwrap_or(false);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test_immutable");
        std::fs::write(&path, b"").unwrap();
        let fd = open(&path, OFlags::RDONLY, Mode::empty()).unwrap();
        let flags = ioctl_getflags(fd.as_fd()).unwrap();
        let set_flags = flags | IFlags::IMMUTABLE;

        if has_cap {
            // Set the flag, verify it is set, then clear it before the tempdir is removed.
            ioctl_setflags(fd.as_fd(), set_flags).unwrap();
            let after = ioctl_getflags(fd.as_fd()).unwrap();
            assert!(after.contains(IFlags::IMMUTABLE));
            // Clear so tempdir cleanup succeeds.
            ioctl_setflags(fd.as_fd(), flags).unwrap();
        } else {
            // Without the capability the kernel must return EPERM.
            let result = ioctl_setflags(fd.as_fd(), set_flags);
            assert!(
                result.is_err(),
                "expected EPERM without CAP_LINUX_IMMUTABLE"
            );
        }
    }
}
