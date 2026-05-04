//! TLPI — open a pidfd for the current process and verify with `pidfd_send_signal` (`pidfd_open`, Linux 5.3).
//!
//! Opens a pidfd for the current process (or a PID from the command line),
//! sends SIGCONT to self via the pidfd, and confirms the fd is valid.
//!
//! Usage: `pidfd_open [pid]`
use anyhow::{Context, Result};
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let pid = if args.len() >= 2 {
        let raw: i32 = args[1].parse().context("pid must be integer")?;
        Pid::from_raw(raw).ok_or_else(|| anyhow::anyhow!("invalid pid {raw}"))?
    } else {
        rustix::process::getpid()
    };

    let pidfd = pidfd_open(pid, PidfdFlags::empty()).context("pidfd_open")?;
    println!("Opened pidfd for pid {}", pid.as_raw_nonzero());

    // Send SIGCONT to self (safe; we're already running).
    pidfd_send_signal(&pidfd, Signal::CONT).context("pidfd_send_signal")?;
    println!("Sent SIGCONT via pidfd — success");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
