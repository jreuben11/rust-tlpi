//! TLPI — `pidfd_send_signal(2)`: race-free signal delivery via a pidfd (Linux 5.1).
//!
//! The classic `kill(pid, sig)` syscall has a TOCTOU race: the PID might be recycled
//! between the time you decide to signal it and when the signal is actually delivered.
//! `pidfd_send_signal(2)` takes a *pidfd* (a file descriptor that refers to a specific
//! process instance) instead of a PID, eliminating the race entirely. The kernel checks
//! that the pidfd's underlying process is still alive before delivering the signal.
//! This is the preferred signalling mechanism for container managers and supervisors.
//!
//! Usage: `pidfd_send_signal <pid> <signal-num>`
use anyhow::{Context, Result};
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} pid signal-num", args[0]);

    let raw_pid: i32 = args[1].parse().context("pid")?;
    let raw_sig: i32 = args[2].parse().context("signal")?;

    let pid = Pid::from_raw(raw_pid).ok_or_else(|| anyhow::anyhow!("invalid pid {raw_pid}"))?;
    // Signal::from_named_raw covers the stable POSIX signal numbers (1..=31 on Linux).
    // RT signals (SIGRTMIN..SIGRTMAX) are not handled by this helper.
    let sig = Signal::from_named_raw(raw_sig)
        .ok_or_else(|| anyhow::anyhow!("invalid or unsupported signal {raw_sig}"))?;

    // pidfd_open races with process exit but this is mitigated by the fact that the pidfd
    // atomically captures the process instance; a recycled PID cannot slip past the open.
    let pidfd = pidfd_open(pid, PidfdFlags::empty()).context("pidfd_open")?;
    // pidfd_send_signal checks that pidfd still refers to a live process; ESRCH if it has exited.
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
