//! TLPI — `pidfd_open(2)`: obtain a stable file-descriptor handle for a process (Linux 5.3).
//!
//! Before `pidfd_open`, the only way to refer to a process was its PID — a 32-bit number
//! that can be recycled after the process exits. A *pidfd* is an `O_CLOEXEC` file descriptor
//! that refers to a specific process instance; it remains valid until closed, even if the
//! PID has been reused. The fd can be monitored with `poll`/`epoll`/`select` (becomes
//! readable when the process exits), used with `pidfd_send_signal(2)` for race-free signalling,
//! and passed via `SCM_RIGHTS` to other processes.
//! This program opens a pidfd and sends `SIGCONT` to self via the pidfd to confirm it works.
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

    // pidfd_open(2) opens a new file descriptor in O_CLOEXEC mode referring to `pid`.
    // PidfdFlags is currently empty (no flags defined in the stable UAPI as of Linux 6.x).
    let pidfd = pidfd_open(pid, PidfdFlags::empty()).context("pidfd_open")?;
    println!("Opened pidfd for pid {}", pid.as_raw_nonzero());

    // SIGCONT sent to a running process has no visible effect — it's already running.
    // We use it here because it is safe to send to ourselves for testing purposes.
    // pidfd_send_signal is race-free: the fd guarantees the signal goes to *this* process instance.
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
