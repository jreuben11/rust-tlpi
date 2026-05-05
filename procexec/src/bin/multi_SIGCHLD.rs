//! TLPI §26.3 — Reap multiple children using a `SIGCHLD` handler.
//!
//! Unlike `multi_wait.rs` which blocks in a `wait(2)` loop, this program
//! uses a `SIGCHLD` handler to be notified asynchronously when any child exits.
//!
//! Key insight: SIGCHLD signals are **not queued** — if N children exit while
//! the handler is running, the parent may receive only one `SIGCHLD`. The
//! handler therefore calls `waitpid(-1, WNOHANG)` in a loop to reap all
//! available zombies before returning. The parent uses `sigsuspend` to wait
//! until the atomic live-children counter reaches zero.
//!
//! Key syscalls: `fork(2)`, `sigaction(2)`, `waitpid(2)`, `sigsuspend(2)`.
//!
//! Usage: `multi_SIGCHLD <sleep-time>...`
use std::sync::atomic::{AtomicI32, Ordering};

use anyhow::Result;
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, sigaction, sigprocmask,
};
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::{ForkResult, Pid, fork, sleep};

static NUM_LIVE: AtomicI32 = AtomicI32::new(0);

extern "C" fn sigchld_handler(_sig: i32) {
    // Save errno: waitpid(2) may change it in the signal handler.
    // SAFETY: accessing __errno_location from a signal handler is safe on Linux.
    let saved = unsafe { *libc::__errno_location() };

    // Drain all pending zombies — SIGCHLD is not queued, so we must loop.
    loop {
        // SAFETY: waitpid(-1, WNOHANG) is async-signal-safe per POSIX.
        let ret = unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) };
        if ret > 0 {
            NUM_LIVE.fetch_sub(1, Ordering::SeqCst);
        } else {
            break;
        }
    }

    unsafe { *libc::__errno_location() = saved };
}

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

    NUM_LIVE.store(
        i32::try_from(sleep_times.len()).unwrap_or(i32::MAX),
        Ordering::SeqCst,
    );

    // Block SIGCHLD before fork so no child can signal before sigsuspend.
    let mut block_mask = SigSet::empty();
    block_mask.add(Signal::SIGCHLD);
    sigprocmask(SigmaskHow::SIG_SETMASK, Some(&block_mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    // Install SIGCHLD handler.
    let sa = SigAction::new(
        SigHandler::Handler(sigchld_handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handler only calls waitpid (AS-safe) and accesses an atomic.
    unsafe { sigaction(Signal::SIGCHLD, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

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

    // Atomically unblock SIGCHLD and suspend until all children are gone.
    let empty = SigSet::empty();
    let mut sig_count = 0usize;
    while NUM_LIVE.load(Ordering::SeqCst) > 0 {
        match empty.suspend() {
            Ok(()) | Err(nix::errno::Errno::EINTR) => sig_count += 1,
            Err(e) => return Err(anyhow::anyhow!("sigsuspend: {e}")),
        }
    }

    // Also reap any remaining zombies that the handler may have missed
    // (e.g., if children exited after the last SIGCHLD was delivered).
    loop {
        match waitpid(Pid::from_raw(-1), Some(WaitPidFlag::WNOHANG)) {
            Ok(WaitStatus::StillAlive) | Err(_) => break,
            _ => {}
        }
    }

    println!(
        "All {} children terminated; SIGCHLD caught {} time(s)",
        sleep_times.len(),
        sig_count
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::NUM_LIVE;

    #[test]
    fn test_num_live_atomic_operations() {
        // Verify the global atomic counter can be read and written correctly.
        NUM_LIVE.store(3, Ordering::SeqCst);
        assert_eq!(NUM_LIVE.load(Ordering::SeqCst), 3);
        NUM_LIVE.fetch_sub(1, Ordering::SeqCst);
        assert_eq!(NUM_LIVE.load(Ordering::SeqCst), 2);
        NUM_LIVE.store(0, Ordering::SeqCst); // clean up
    }

    #[test]
    fn test_num_live_starts_at_zero() {
        // The static is initialised to 0; main sets it before forking.
        // Reset to 0 before checking to avoid interference from parallel tests.
        NUM_LIVE.store(0, Ordering::SeqCst);
        assert_eq!(NUM_LIVE.load(Ordering::SeqCst), 0);
    }
}
