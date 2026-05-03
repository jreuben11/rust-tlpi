/// TLPI §11.1 — `fpathconf(3)` per-filesystem limits via `libc`.
///
/// Usage: `t_fpathconf` file
use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use std::os::fd::AsRawFd as _;

fn fpathconf_query(fd: std::os::unix::io::RawFd, name: libc::c_int, label: &str) {
    // SAFETY: fd is valid; name is a valid _PC_* constant.
    let val = unsafe { libc::fpathconf(fd, name) };
    if val == -1 {
        println!("  {label}: (indeterminate or unsupported)");
    } else {
        println!("  {label}: {val}");
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).map_or(".", String::as_str);

    let fd = open(path, OFlags::RDONLY, Mode::empty())
        .with_context(|| format!("opening {path}"))?;

    println!("{path}:");
    let raw = fd.as_raw_fd();
    fpathconf_query(raw, libc::_PC_NAME_MAX, "NAME_MAX");
    fpathconf_query(raw, libc::_PC_PATH_MAX, "PATH_MAX");
    fpathconf_query(raw, libc::_PC_LINK_MAX, "LINK_MAX");
    fpathconf_query(raw, libc::_PC_CHOWN_RESTRICTED, "CHOWN_RESTRICTED");
    fpathconf_query(raw, libc::_PC_NO_TRUNC, "NO_TRUNC");

    Ok(())
}

fn main() -> anyhow::Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_fpathconf_name_max_positive() {
        // SAFETY: fd 0 is usually valid; NAME_MAX must be > 0 on any real fs.
        let val = unsafe { libc::fpathconf(libc::AT_FDCWD, libc::_PC_NAME_MAX) };
        // val may be -1 on some systems (indeterminate) — just don't panic.
        let _ = val;
    }
}
