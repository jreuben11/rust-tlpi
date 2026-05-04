//! TLPI — send a signal to a process via its pidfd (`pidfd_send_signal`, Linux 5.1).
//!
//! Usage: `pidfd_send_signal <pid> <signal>` where signal is a number
use anyhow::{Context, Result};
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} pid signal-num", args[0]);

    let raw_pid: i32 = args[1].parse().context("pid")?;
    let raw_sig: i32 = args[2].parse().context("signal")?;

    let pid = Pid::from_raw(raw_pid).ok_or_else(|| anyhow::anyhow!("invalid pid {raw_pid}"))?;
    // Signal::from_named_raw handles standard named signals (not SIGRTMIN..SIGRTMAX).
    let sig = Signal::from_named_raw(raw_sig)
        .ok_or_else(|| anyhow::anyhow!("invalid or unsupported signal {raw_sig}"))?;

    let pidfd = pidfd_open(pid, PidfdFlags::empty()).context("pidfd_open")?;
    pidfd_send_signal(&pidfd, sig).context("pidfd_send_signal")?;
    println!("Sent signal {raw_sig} to pid {raw_pid} via pidfd");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
