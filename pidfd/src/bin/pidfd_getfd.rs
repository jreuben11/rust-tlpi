//! TLPI — duplicate an fd from another process via pidfd (`pidfd_getfd`, Linux 5.6).
//!
//! Opens a pidfd for the current process and duplicates fd 1 (stdout) as a demo.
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

    let pidfd = pidfd_open(pid, PidfdFlags::empty()).context("pidfd_open")?;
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
