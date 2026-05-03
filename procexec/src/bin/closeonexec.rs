//! TLPI §27.4 — `O_CLOEXEC`: file descriptor closed on `execve`.
//!
//! Opens a file with and without `O_CLOEXEC`, then execs `/bin/ls /proc/self/fd`
//! to show which fds survived the exec.
use std::ffi::CString;
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use nix::unistd::execve;
use rustix::fs::{Mode, OFlags, open};

fn main() -> Result<()> {
    let inherited =
        open("/dev/null", OFlags::RDONLY, Mode::empty()).context("open without O_CLOEXEC")?;

    let cloexec_fd = open("/dev/null", OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())
        .context("open with O_CLOEXEC")?;

    println!(
        "inherited={} cloexec={}",
        inherited.as_raw_fd(),
        cloexec_fd.as_raw_fd()
    );
    println!("(O_CLOEXEC fd will be closed after exec; fd_keep will survive)");

    let path = CString::new("/bin/ls").unwrap();
    let argv: Vec<CString> = ["ls", "/proc/self/fd"]
        .iter()
        .map(|s| CString::new(*s).unwrap())
        .collect();
    let envp: Vec<CString> = vec![];

    execve(&path, &argv, &envp).map_err(|e| anyhow::anyhow!("execve: {e}"))?;
    unreachable!("execve only returns on error")
}
