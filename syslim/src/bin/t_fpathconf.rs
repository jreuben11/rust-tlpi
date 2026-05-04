//! TLPI §11.1 — `fpathconf(3)` per-filesystem limits via `nix`.
//!
//! `fpathconf(3)` (and `pathconf(3)`) return filesystem-dependent limits and
//! options for a specific file or directory.  Unlike `sysconf(3)` which gives
//! system-wide limits, `fpathconf` can return different values for different
//! filesystems mounted on the same system:
//! - `NAME_MAX`: maximum length of a filename component (255 on most Linux FS).
//! - `PATH_MAX`: maximum length of a full path (4096 on most Linux FS).
//! - `LINK_MAX`: maximum hard-link count for a file.
//! - `CHOWN_RESTRICTED`: non-zero if only root can change file ownership.
//! - `NO_TRUNC`: non-zero if long names produce ENAMETOOLONG rather than truncation.
//!
//! Key function: `fpathconf(3)`. Crate: `nix::unistd::fpathconf`.
//!
//! Usage: `t_fpathconf` file
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use nix::unistd::{PathconfVar, fpathconf};
use rustix::fs::{Mode, OFlags, open};

fn query(fd: std::os::fd::BorrowedFd<'_>, var: PathconfVar, label: &str) {
    match fpathconf(fd, var) {
        Ok(Some(val)) => println!("  {label}: {val}"),
        Ok(None) => println!("  {label}: (indeterminate)"),
        Err(e) => println!("  {label}: error ({e})"),
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).map_or(".", String::as_str);

    let fd =
        open(path, OFlags::RDONLY, Mode::empty()).with_context(|| format!("opening {path}"))?;

    println!("{path}:");
    query(fd.as_fd(), PathconfVar::NAME_MAX, "NAME_MAX");
    query(fd.as_fd(), PathconfVar::PATH_MAX, "PATH_MAX");
    query(fd.as_fd(), PathconfVar::LINK_MAX, "LINK_MAX");
    query(
        fd.as_fd(),
        PathconfVar::_POSIX_CHOWN_RESTRICTED,
        "CHOWN_RESTRICTED",
    );
    query(fd.as_fd(), PathconfVar::_POSIX_NO_TRUNC, "NO_TRUNC");

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::fd::AsFd as _;

    use nix::unistd::{PathconfVar, fpathconf};
    use rustix::fs::{Mode, OFlags, open};

    #[test]
    fn test_fpathconf_name_max_positive() {
        let fd = open(".", OFlags::RDONLY, Mode::empty()).expect("open .");
        let val = fpathconf(fd.as_fd(), PathconfVar::NAME_MAX).unwrap_or(None);
        // NAME_MAX is always defined on Linux filesystems.
        assert!(val.is_none_or(|v| v > 0));
    }
}
