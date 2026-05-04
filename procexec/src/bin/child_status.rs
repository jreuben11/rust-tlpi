//! TLPI §26.1 — Decode `waitpid(2)` status: normal exit, signal termination, stop.
//!
//! `waitpid(2)` returns a raw integer encoding the child's fate. The C macros
//! `WIFEXITED`, `WIFSIGNALED`, `WEXITSTATUS`, and `WTERMSIG` decode it. `nix`
//! wraps this as the `WaitStatus` enum, making each case explicit. This binary
//! forks two children: one exits normally with code 42, the other raises
//! `SIGABRT` to demonstrate signal-killed status. Running the binary shows the
//! difference between "exited(code)" and "signaled(signal)" wait results.
//!
//! Key syscalls: `fork(2)`, `waitpid(2)`, `raise(3)`, `kill(2)`.
//!
//! Usage: `child_status`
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
    // Child 1 exits normally; `WIFEXITED` is true and `WEXITSTATUS` is 42.
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => std::process::exit(42),
        ForkResult::Parent { child } => {
            let status = waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            describe(status);
        }
    }

    // Child 2 raises `SIGABRT`; the default disposition is core dump + terminate,
    // so `WIFSIGNALED` is true and `WTERMSIG` returns `SIGABRT`.
    // SAFETY: single-threaded; no mutexes held across fork.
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
