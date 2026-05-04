//! TLPI — duplicate an open file descriptor from another process via `pidfd_getfd(2)` (Linux 5.6).
//!
//! `pidfd_getfd(2)` installs a duplicate of a file descriptor from the target process into
//! the calling process's file-descriptor table. This is conceptually similar to
//! `SCM_RIGHTS` ancillary messages over a Unix socket, but does not require the target
//! process's cooperation — only `ptrace(2)` access permission (`CAP_SYS_PTRACE` or same UID).
//! It enables container runtimes, debuggers, and monitoring tools to access a process's
//! open files without modifying the target or injecting code into it.
//! Here we open a pidfd for ourselves (or a specified PID) and duplicate fd 1 (stdout)
//! to demonstrate the syscall interface.
//!
//! Usage: `pidfd_getfd [pid [target-fd]]`
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use rustix::process::{ForeignRawFd, Pid, PidfdFlags, PidfdGetfdFlags, pidfd_getfd, pidfd_open};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let pid = if args.len() >= 2 {
        let raw: i32 = args[1].parse().context("pid")?;
        Pid::from_raw(raw).ok_or_else(|| anyhow::anyhow!("invalid pid {raw}"))?
    } else {
        rustix::process::getpid()
    };
    let target_fd: ForeignRawFd = if args.len() >= 3 {
        args[2].parse().context("target-fd")?
    } else {
        1 // stdout
    };

    // pidfd_open obtains a file descriptor that refers to the target process,
    // valid as long as the OwnedFd is alive (even if the process has since exited).
    let pidfd = pidfd_open(pid, PidfdFlags::empty()).context("pidfd_open")?;
    // pidfd_getfd installs a dup of `target_fd` from the target process into our table.
    // Requires CAP_SYS_PTRACE or ptrace-access to the target (same UID, no Yama policy block).
    let duped = pidfd_getfd(&pidfd, target_fd, PidfdGetfdFlags::empty()).context("pidfd_getfd")?;
    println!(
        "Duplicated fd {target_fd} from pid {} \u{2192} new fd {}",
        pid.as_raw_nonzero(),
        duped.as_raw_fd(),
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
