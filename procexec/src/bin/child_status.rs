//! TLPI §26.1 — Interpret `waitpid(2)` status with `WIFEXITED` etc.
//!
//! Forks a child that either exits normally or raises a signal, then the
//! parent prints a human-readable description of the status.
use anyhow::Result;
use nix::sys::signal::Signal;
use nix::sys::wait::{WaitStatus, waitpid};
use nix::unistd::{ForkResult, fork};

fn describe(status: WaitStatus) {
    match status {
        WaitStatus::Exited(pid, code) => println!("child {pid} exited with status {code}"),
        WaitStatus::Signaled(pid, sig, core) => {
            println!(
                "child {pid} killed by signal {sig:?}{}",
                if core { " (core dumped)" } else { "" }
            );
        }
        WaitStatus::Stopped(pid, sig) => println!("child {pid} stopped by signal {sig:?}"),
        WaitStatus::Continued(pid) => println!("child {pid} continued"),
        _ => println!("unknown wait status"),
    }
}

fn main() -> Result<()> {
    // Child 1: normal exit.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => std::process::exit(42),
        ForkResult::Parent { child } => {
            let status = waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            describe(status);
        }
    }

    // Child 2: killed by SIGABRT.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            nix::sys::signal::raise(Signal::SIGABRT).map_err(|e| anyhow::anyhow!("raise: {e}"))?;
            std::process::exit(0);
        }
        ForkResult::Parent { child } => {
            let status = waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            describe(status);
        }
    }
    Ok(())
}
