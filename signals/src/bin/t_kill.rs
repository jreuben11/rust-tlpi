//! TLPI §20.5 — `kill(2)`: send a signal to a process.
//!
//! `kill(2)` has a misleading name — it sends *any* signal, not just lethal ones.
//! The kernel checks that the sender has permission to signal the target:
//! - A process may always signal itself.
//! - The real or effective UID of the sender must match the real UID or saved
//!   set-user-ID of the target, OR the sender must have `CAP_KILL`.
//! - PID 0 means "every process in the same process group".
//! - PID -1 means "every process the caller has permission to signal" (broadcast).
//!
//! Key syscall: `kill(2)`. Crate: `nix::sys::signal::kill`.
//!
//! Usage: `t_kill` pid sig-num
//!   sig-num: signal number (e.g. 2 for SIGINT, 9 for SIGKILL)
use anyhow::{Context, Result};
use nix::sys::signal::Signal;
use nix::unistd::Pid;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} pid sig-num", args[0]);

    let pid_raw: i32 = args[1].parse().context("pid must be an integer")?;
    let signum: i32 = args[2].parse().context("sig-num must be an integer")?;
    // Signal::try_from validates the number against the known signal table;
    // it rejects values outside 1..SIGRTMAX and returns an error for unknowns.
    let sig = Signal::try_from(signum).map_err(|_| anyhow::anyhow!("unknown signal {signum}"))?;

    // nix::sys::signal::kill wraps kill(2) with a type-safe Signal enum.
    // On success the signal is delivered asynchronously (or synchronously when
    // sender == target and the signal is unblocked, as with self-delivery).
    nix::sys::signal::kill(Pid::from_raw(pid_raw), sig)
        .map_err(|e| anyhow::anyhow!("kill({pid_raw}, {sig:?}): {e}"))?;

    println!("Sent {sig:?} ({signum}) to PID {pid_raw}");

    Ok(())
}
