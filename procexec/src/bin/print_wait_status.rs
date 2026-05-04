//! TLPI §26.1 — Decode and pretty-print `waitpid(2)` / `wait(2)` status.
//!
//! The C version of this is a library utility (`print_wait_status.c`) shared by
//! several TLPI examples. In Rust the `nix` crate's `WaitStatus` enum already
//! encodes every case as a discriminated union, making the bit-twiddling of the
//! C `W*` macros unnecessary. This binary exercises all four status variants:
//!
//! - Normal exit (WIFEXITED) — child calls exit(42)
//! - Signal termination (WIFSIGNALED) — child raises SIGABRT
//! - Stopped (WIFSTOPPED) — parent sends SIGSTOP, waits with WUNTRACED
//! - Continued (WIFCONTINUED) — parent sends SIGCONT, waits with WCONTINUED
//!
//! Key syscalls: `fork(2)`, `waitpid(2)`, `kill(2)`.
//!
//! Usage: `print_wait_status`
use anyhow::Result;
use nix::sys::signal::Signal;
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::{ForkResult, fork, getpid};

fn print_status(msg: &str, status: WaitStatus) {
    print!("{msg}");
    match status {
        WaitStatus::Exited(pid, code) => println!("child {pid} exited, status={code}"),
        WaitStatus::Signaled(pid, sig, core) => println!(
            "child {pid} killed by signal {sig:?}{}",
            if core { " (core dumped)" } else { "" }
        ),
        WaitStatus::Stopped(pid, sig) => println!("child {pid} stopped by signal {sig:?}"),
        WaitStatus::Continued(pid) => println!("child {pid} continued"),
        WaitStatus::StillAlive => println!("child still alive (WNOHANG, no change yet)"),
        _ => println!("unexpected wait status"),
    }
}

fn main() -> Result<()> {
    // --- Case 1: normal exit ---
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => std::process::exit(42),
        ForkResult::Parent { child } => {
            let s = waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            print_status("exit(42): ", s);
        }
    }

    // --- Case 2: signal termination ---
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            nix::sys::signal::raise(Signal::SIGABRT)
                .map_err(|e| anyhow::anyhow!("raise: {e}"))?;
            std::process::exit(0); // unreachable
        }
        ForkResult::Parent { child } => {
            let s = waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            print_status("SIGABRT:  ", s);
        }
    }

    // --- Cases 3+4: stopped then continued ---
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            // Wait indefinitely; parent controls us via signals.
            nix::unistd::pause();
            std::process::exit(0);
        }
        ForkResult::Parent { child } => {
            let parent_pid = getpid();
            // Stop the child so we can observe WIFSTOPPED.
            nix::sys::signal::kill(child, Signal::SIGSTOP)
                .map_err(|e| anyhow::anyhow!("kill SIGSTOP: {e}"))?;
            let s = waitpid(child, Some(WaitPidFlag::WUNTRACED))
                .map_err(|e| anyhow::anyhow!("waitpid WUNTRACED: {e}"))?;
            print!("SIGSTOP ({parent_pid}→{child}): ");
            print_status("", s);

            // Resume child and observe WIFCONTINUED.
            nix::sys::signal::kill(child, Signal::SIGCONT)
                .map_err(|e| anyhow::anyhow!("kill SIGCONT: {e}"))?;
            let s = waitpid(child, Some(WaitPidFlag::WCONTINUED))
                .map_err(|e| anyhow::anyhow!("waitpid WCONTINUED: {e}"))?;
            print!("SIGCONT ({parent_pid}→{child}): ");
            print_status("", s);

            // Now terminate and reap the child.
            nix::sys::signal::kill(child, Signal::SIGTERM)
                .map_err(|e| anyhow::anyhow!("kill SIGTERM: {e}"))?;
            waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid final: {e}"))?;
        }
    }
    Ok(())
}
