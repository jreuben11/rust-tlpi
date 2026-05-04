//! TLPI §24.4 — Race between parent and child after `fork(2)`.
//!
//! After fork, neither the parent nor the child is guaranteed to run first.
//! Linux historically ran the parent first for copy-on-write efficiency, but this changed
//! across kernel versions and can be tuned via
//! `/proc/sys/kernel/sched_child_runs_first`. This binary forks N children in a
//! loop and has each process print whether it is the parent or the child, letting
//! the caller observe the actual scheduling order.
//!
//! Key syscalls: `fork(2)`, `wait(2)`.
//!
//! Usage: `fork_whos_on_first [num-children]`
use std::io::Write;

use anyhow::Result;
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork};

fn main() -> Result<()> {
    let num_children: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);

    // Flush stdout before fork so the buffer is empty in both processes.
    let stdout = std::io::stdout();

    for j in 0..num_children {
        // SAFETY: single-threaded; no mutexes or complex runtime state held.
        match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
            ForkResult::Child => {
                writeln!(&stdout, "{j} child").map_err(|e| anyhow::anyhow!("write: {e}"))?;
                // Use _exit so the child does not run atexit handlers or flush
                // stdio buffers that were copied from the parent.
                unsafe { libc::_exit(0) };
            }
            ForkResult::Parent { .. } => {
                writeln!(&stdout, "{j} parent").map_err(|e| anyhow::anyhow!("write: {e}"))?;
                // Wait for this child before forking the next one so loop
                // variables remain coherent across iterations.
                wait().map_err(|e| anyhow::anyhow!("wait: {e}"))?;
            }
        }
    }
    Ok(())
}
