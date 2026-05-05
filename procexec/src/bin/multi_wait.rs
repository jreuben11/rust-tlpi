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
use nix::sys::wait::{WaitStatus, wait};
use nix::unistd::{ForkResult, fork, sleep};

/// Format a `WaitStatus` into a human-readable one-line description.
fn format_status(status: WaitStatus) -> String {
    match status {
        WaitStatus::Exited(pid, code) => format!("child {pid} exited, status={code}"),
        WaitStatus::Signaled(pid, sig, core) => format!(
            "child {pid} killed by signal {sig:?}{}",
            if core { " (core dumped)" } else { "" }
        ),
        WaitStatus::Stopped(pid, sig) => format!("child {pid} stopped by {sig:?}"),
        WaitStatus::Continued(pid) => format!("child {pid} continued"),
        WaitStatus::StillAlive => "no child changed state (WNOHANG)".to_owned(),
        _ => "unrecognised wait status".to_owned(),
    }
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
                println!("wait() → {} (reaped={num_reaped})", format_status(status));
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

#[cfg(test)]
mod tests {
    use nix::sys::signal::Signal;
    use nix::sys::wait::WaitStatus;
    use nix::unistd::Pid;

    use super::format_status;

    fn pid(n: i32) -> Pid {
        Pid::from_raw(n)
    }

    #[test]
    fn test_format_status_exited_zero() {
        assert_eq!(
            format_status(WaitStatus::Exited(pid(1), 0)),
            "child 1 exited, status=0"
        );
    }

    #[test]
    fn test_format_status_exited_nonzero() {
        assert_eq!(
            format_status(WaitStatus::Exited(pid(5), 42)),
            "child 5 exited, status=42"
        );
    }

    #[test]
    fn test_format_status_signaled_no_core() {
        let s = format_status(WaitStatus::Signaled(pid(9), Signal::SIGTERM, false));
        assert_eq!(s, "child 9 killed by signal SIGTERM");
    }

    #[test]
    fn test_format_status_signaled_core() {
        let s = format_status(WaitStatus::Signaled(pid(3), Signal::SIGABRT, true));
        assert_eq!(s, "child 3 killed by signal SIGABRT (core dumped)");
    }

    #[test]
    fn test_format_status_stopped() {
        let s = format_status(WaitStatus::Stopped(pid(7), Signal::SIGSTOP));
        assert!(s.contains("stopped"));
    }

    #[test]
    fn test_format_status_still_alive() {
        let s = format_status(WaitStatus::StillAlive);
        assert!(s.contains("WNOHANG"));
    }
}
