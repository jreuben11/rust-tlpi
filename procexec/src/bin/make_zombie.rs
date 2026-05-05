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
use nix::unistd::{ForkResult, Pid, fork};

/// Return true if the process with the given PID is currently in zombie state.
fn is_zombie(pid: Pid) -> bool {
    let path = format!("/proc/{pid}/status");
    std::fs::read_to_string(&path)
        .is_ok_and(|s| s.contains("Z (zombie)") || s.contains("Z (Zombie)"))
}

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
    for _ in 0..1000 {
        if is_zombie(child) {
            println!("Child (PID={child}) is now a zombie");
            break;
        }
        if !std::path::Path::new(&format!("/proc/{child}")).exists() {
            break; // /proc entry gone — child was already reaped somehow.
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

#[cfg(test)]
mod tests {
    use nix::unistd::Pid;

    use super::is_zombie;

    #[test]
    fn test_is_zombie_self_is_not() {
        // The current process is running, not a zombie.
        let pid = Pid::from_raw(std::process::id().try_into().unwrap());
        assert!(!is_zombie(pid));
    }

    #[test]
    fn test_is_zombie_nonexistent_pid() {
        // PID 0 is the kernel idle task and has no /proc entry readable as a process.
        // Any non-existent PID should return false.
        assert!(!is_zombie(Pid::from_raw(i32::MAX)));
    }

    #[test]
    fn test_is_zombie_init_is_not() {
        // PID 1 (init/systemd) is never a zombie.
        assert!(!is_zombie(Pid::from_raw(1)));
    }
}
