//! TLPI §26.2 — Create a zombie process and confirm it in `/proc`.
//!
//! A process becomes a **zombie** (`Z` state) when it exits but its parent has
//! not yet called `wait(2)` to collect the exit status. The kernel retains a
//! small process-table entry (the exit status and PID) until the parent reaps
//! it. Sending `SIGKILL` to a zombie has no effect — it is already dead; only
//! `wait(2)` by the parent (or parent exit, which causes init to adopt and reap)
//! can remove the zombie.
//!
//! This binary creates a zombie by forking a child that exits immediately, then
//! the parent reads `/proc/<child>/status` to confirm the `Z (zombie)` state
//! before finally calling `waitpid` to clean up.
//!
//! Key syscalls: `fork(2)`, `waitpid(2)`.
//!
//! Usage: `make_zombie`
use anyhow::Result;
use nix::sys::signal::Signal;
use nix::sys::wait::waitpid;
use nix::unistd::{ForkResult, fork};

fn main() -> Result<()> {
    println!("Parent PID={}", std::process::id());

    // SAFETY: single-threaded; no mutexes held across fork.
    let child = match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            println!(
                "Child (PID={}) exiting to become zombie",
                std::process::id()
            );
            unsafe { libc::_exit(0) };
        }
        ForkResult::Parent { child } => child,
    };

    // Poll /proc until the child appears as a zombie; the child has just called
    // _exit() so this should complete in microseconds.
    let status_path = format!("/proc/{child}/status");
    for _ in 0..1000 {
        if let Ok(content) = std::fs::read_to_string(&status_path) {
            if content.contains("Z (zombie)") || content.contains("Z (Zombie)") {
                println!("Child (PID={child}) is now a zombie");
                break;
            }
        } else {
            // /proc entry gone — child was already reaped somehow.
            break;
        }
        // Brief yield to allow the child's _exit to complete.
        std::thread::yield_now();
    }

    // Demonstrate that SIGKILL has no effect on a zombie.
    println!("Sending SIGKILL to zombie (PID={child}) — should have no effect");
    nix::sys::signal::kill(child, Signal::SIGKILL).ok();

    // Now reap the zombie: the zombie entry is removed from the process table.
    waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
    println!("Zombie (PID={child}) reaped");
    Ok(())
}
