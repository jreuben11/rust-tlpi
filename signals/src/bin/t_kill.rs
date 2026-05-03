/// TLPI §20.5 — `kill(2)` send a signal to a process.
///
/// Usage: `t_kill` pid sig-num
///   sig-num: signal number (e.g. 2 for SIGINT, 9 for SIGKILL)
use anyhow::{Context, Result};
use nix::sys::signal::Signal;
use nix::unistd::Pid;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} pid sig-num", args[0]);

    let pid_raw: i32 = args[1].parse().context("pid must be an integer")?;
    let signum: i32 = args[2].parse().context("sig-num must be an integer")?;
    let sig = Signal::try_from(signum).map_err(|_| anyhow::anyhow!("unknown signal {signum}"))?;

    nix::sys::signal::kill(Pid::from_raw(pid_raw), sig)
        .map_err(|e| anyhow::anyhow!("kill({pid_raw}, {sig:?}): {e}"))?;

    println!("Sent {sig:?} ({signum}) to PID {pid_raw}");

    Ok(())
}
