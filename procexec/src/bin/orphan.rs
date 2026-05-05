//! TLPI §26.2 — Orphaned child reparented to `init(1)` (or a sub-reaper).
//!
//! When a parent exits before its child, the child becomes **orphaned**: its
//! `PPID` changes from the original parent's PID to either `1` (traditional
//! `init`) or the PID of a **child subreaper** registered via
//! `prctl(PR_SET_CHILD_SUBREAPER, 1)`. On modern Linux with systemd, the
//! orphan is typically adopted by the user's systemd session manager or the
//! nearest subreaper in the process tree, not by PID 1 directly.
//!
//! The child polls `getppid()` in a loop until the value changes, confirming
//! reparenting. The parent sleeps briefly then exits, triggering the adoption.
//!
//! Key syscalls: `fork(2)`, `getppid(2)`.
//!
//! Usage: `orphan [parent-sleep-secs]`
use nix::unistd::{ForkResult, Pid, fork, getpid, getppid, sleep};

/// Read the `PPid` of process `pid` from its `/proc/<pid>/status` file.
fn proc_ppid(pid: Pid) -> Option<Pid> {
    let content = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("PPid:\t") {
            return rest.trim().parse().ok().map(Pid::from_raw);
        }
    }
    None
}

fn main() {
    let parent_sleep: u32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);

    let orig_ppid = getpid();

    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            // Poll /proc/<self>/status until PPid changes — confirms reparenting.
            let self_pid = getpid();
            loop {
                let ppid = proc_ppid(self_pid).unwrap_or_else(getppid);
                println!("[child] PID={self_pid} PPID={ppid}");
                if ppid != orig_ppid {
                    println!("[child] orphaned — new PPID={ppid}");
                    break;
                }
                // Sleep 1s between checks; parent exits after parent_sleep secs.
                sleep(1);
            }
            unsafe { libc::_exit(0) };
        }
        Ok(ForkResult::Parent { child }) => {
            println!(
                "[parent] PID={} sleeping {parent_sleep}s, child={child}",
                std::process::id()
            );
            sleep(parent_sleep);
            println!("[parent] exiting — child will be adopted");
            // Parent exits; child is reparented to init/subreaper automatically.
        }
        Err(e) => {
            eprintln!("fork: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use nix::unistd::{Pid, getpid, getppid};

    use super::proc_ppid;

    #[test]
    fn test_proc_ppid_self() {
        let self_pid = getpid();
        let ppid_from_proc = proc_ppid(self_pid);
        let ppid_from_syscall = getppid();
        assert_eq!(
            ppid_from_proc,
            Some(ppid_from_syscall),
            "proc_ppid should match getppid()"
        );
    }

    #[test]
    fn test_proc_ppid_nonexistent() {
        assert_eq!(proc_ppid(Pid::from_raw(i32::MAX)), None);
    }
}
