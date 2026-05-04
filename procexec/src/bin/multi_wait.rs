//! TLPI §26.1 — Reap multiple children with `wait(2)` in a loop.
//!
//! This binary forks one child for each command-line sleep-time argument. Each
//! child sleeps for the specified number of seconds and then exits. The parent
//! calls `wait(2)` in a loop, printing the PID of each terminated child. When
//! `wait` returns `ECHILD` (no more children), the parent exits.
//!
//! The demo shows that `wait` returns children in termination order, not
//! creation order — whichever child finishes first is reaped first.
//!
//! Key syscalls: `fork(2)`, `wait(2)`.
//!
//! Usage: `multi_wait <sleep-time>...`
use anyhow::Result;
use nix::errno::Errno;
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork, sleep};

fn main() -> Result<()> {
    let sleep_times: Vec<u32> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap_or(0))
        .collect();

    if sleep_times.is_empty() {
        anyhow::bail!(
            "Usage: {} <sleep-time>...",
            std::env::args().next().unwrap_or_default()
        );
    }

    for (i, &secs) in sleep_times.iter().enumerate() {
        // SAFETY: single-threaded per iteration; no mutexes held across fork.
        match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
            ForkResult::Child => {
                println!(
                    "[child {}] PID={} sleeping {secs}s",
                    i + 1,
                    std::process::id()
                );
                sleep(secs);
                unsafe { libc::_exit(0) };
            }
            ForkResult::Parent { .. } => {}
        }
    }

    // Parent: reap children as they finish; ECHILD means all are gone.
    let mut num_reaped = 0;
    loop {
        match wait() {
            Ok(status) => {
                num_reaped += 1;
                println!(
                    "wait() returned child PID={:?} (reaped={num_reaped})",
                    status.pid()
                );
            }
            Err(Errno::ECHILD) => {
                println!("No more children - bye!");
                break;
            }
            Err(e) => return Err(anyhow::anyhow!("wait: {e}")),
        }
    }
    Ok(())
}
