//! TLPI §20.5 — Send signals to another process in a tight loop (`sig_sender`).
//!
//! Sends `num-sigs` signals of the given signal number to `pid` as fast as
//! possible, then sends `SIGTERM` to tell the receiver we are done.
//! Pair with `sig_receiver` to measure signal delivery and queueing.
//!
//! Usage: `sig_sender <pid> <num-sigs> <sig-num>`
use anyhow::{Context, Result};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        anyhow::bail!("Usage: {} <pid> <num-sigs> <sig-num>", args[0]);
    }

    let pid: i32 = args[1].parse().context("pid")?;
    let num_sigs: u32 = args[2].parse().context("num-sigs")?;
    let sig_num: i32 = args[3].parse().context("sig-num")?;

    let pid = Pid::from_raw(pid);
    let signal =
        Signal::try_from(sig_num).map_err(|_| anyhow::anyhow!("invalid signal {sig_num}"))?;

    println!("Sending {num_sigs} x {signal} to PID {pid}...");
    for _ in 0..num_sigs {
        kill(pid, signal).map_err(|e| anyhow::anyhow!("kill: {e}"))?;
    }

    kill(pid, Signal::SIGTERM).map_err(|e| anyhow::anyhow!("kill SIGTERM: {e}"))?;
    println!("Done. Sent SIGTERM.");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
