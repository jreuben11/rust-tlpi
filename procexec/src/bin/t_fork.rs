//! TLPI §24.2 — Basic `fork(2)`: create a child process.
//!
//! `fork(2)` is the only way to create a new process on Linux (ignoring
//! `clone(2)` which is its generalisation). It duplicates the calling process:
//! both parent and child continue from the instruction after the `fork` call.
//! The return value is the only difference — 0 in the child, child's PID in
//! the parent. File descriptors, signal dispositions, and memory mappings
//! (copy-on-write) are inherited. The parent should call `waitpid(2)` to
//! reap the child and prevent it becoming a zombie.
//!
//! Key syscalls: `fork(2)`, `getppid(2)`, `waitpid(2)`.
//!
//! Usage: `t_fork`
use anyhow::Result;
use nix::unistd::{ForkResult, fork, getppid};

fn main() -> Result<()> {
    // SAFETY: fork is always safe in a single-threaded process.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            // `getppid(2)` in the child returns the parent's PID; if the parent
            // exits before the child, `getppid()` would return 1 (init/systemd).
            println!("[child] PID={} PPID={}", std::process::id(), getppid());
        }
        ForkResult::Parent { child } => {
            println!("[parent] PID={} child={child}", std::process::id());
            // `waitpid(2)` blocks until the child changes state and reaps the
            // zombie entry from the process table; without it the child becomes
            // a zombie until this parent exits.
            nix::sys::wait::waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            println!("[parent] child exited");
        }
    }
    Ok(())
}
