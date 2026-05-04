//! TLPI §27.4 — `O_CLOEXEC`: automatically close a file descriptor on `execve(2)`.
//!
//! By default, open file descriptors are inherited across `execve(2)`. This is
//! often undesirable (e.g., a web server that execs a CGI script should not
//! give the script access to its listening socket). The `O_CLOEXEC` flag (or
//! `FD_CLOEXEC` via `fcntl(2)`) marks a descriptor as close-on-exec: the kernel
//! closes it atomically during `execve(2)`. Using `O_CLOEXEC` at open time
//! avoids the race between `open(2)` and a later `fcntl(F_SETFD)` in a
//! multi-threaded program where another thread could fork in between.
//!
//! Key syscalls: `open(2)` with `O_CLOEXEC`, `execve(2)`, `fcntl(2) F_SETFD`.
//!
//! Usage: `closeonexec`
use std::ffi::CString;
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use nix::unistd::execve;
use rustix::fs::{Mode, OFlags, open};

fn main() -> Result<()> {
    // No `O_CLOEXEC` → this fd number will appear in `/proc/self/fd` after exec.
    let inherited =
        open("/dev/null", OFlags::RDONLY, Mode::empty()).context("open without O_CLOEXEC")?;

    // `O_CLOEXEC` → the kernel closes this fd atomically inside `execve(2)`,
    // so it will NOT appear in `/proc/self/fd` in the new process image.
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

    // `execve(2)` replaces this process image; the kernel applies `FD_CLOEXEC`
    // flags before the new image starts. After exec, only `inherited` survives.
    execve(&path, &argv, &envp).map_err(|e| anyhow::anyhow!("execve: {e}"))?;
    unreachable!("execve only returns on error")
}
