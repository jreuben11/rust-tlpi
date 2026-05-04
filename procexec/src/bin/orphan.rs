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
use nix::unistd::{ForkResult, fork, getpid, getppid, sleep};

fn main() {
    let parent_sleep: u32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);

    let orig_ppid = getpid();

    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            // Poll getppid() until it changes — signals reparenting.
            loop {
                let ppid = getppid();
                println!("[child] PID={} PPID={ppid}", std::process::id());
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
