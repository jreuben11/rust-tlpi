//! TLPI §26.1 — Decode and pretty-print `waitpid(2)` / `wait(2)` status.
//!
//! The C version of this is a library utility (`print_wait_status.c`) shared by
//! several TLPI examples. In Rust the `nix` crate's `WaitStatus` enum already
//! encodes every case as a discriminated union, making the bit-twiddling of the
//! C `W*` macros unnecessary. This binary exercises all four status variants:
//!
//! - Normal exit (WIFEXITED) — child calls exit(42)
//! - Signal termination (WIFSIGNALED) — child raises SIGABRT
//! - Stopped (WIFSTOPPED) — parent sends SIGSTOP, waits with WUNTRACED
//! - Continued (WIFCONTINUED) — parent sends SIGCONT, waits with WCONTINUED
//!
//! Key syscalls: `fork(2)`, `waitpid(2)`, `kill(2)`.
//!
//! Usage: `print_wait_status`
use anyhow::Result;
use nix::sys::signal::Signal;
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::{ForkResult, fork, getpid};

/// Format a `WaitStatus` into a human-readable description.
fn format_status(status: WaitStatus) -> String {
    match status {
        WaitStatus::Exited(pid, code) => format!("child {pid} exited, status={code}"),
        WaitStatus::Signaled(pid, sig, core) => format!(
            "child {pid} killed by signal {sig:?}{}",
            if core { " (core dumped)" } else { "" }
        ),
        WaitStatus::Stopped(pid, sig) => format!("child {pid} stopped by signal {sig:?}"),
        WaitStatus::Continued(pid) => format!("child {pid} continued"),
        WaitStatus::StillAlive => "child still alive (WNOHANG, no change yet)".to_owned(),
        _ => "unexpected wait status".to_owned(),
    }
}

fn print_status(msg: &str, status: WaitStatus) {
    println!("{msg}{}", format_status(status));
}

fn main() -> Result<()> {
    // --- Case 1: normal exit ---
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => std::process::exit(42),
        ForkResult::Parent { child } => {
            let s = waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            print_status("exit(42): ", s);
        }
    }

    // --- Case 2: signal termination ---
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            nix::sys::signal::raise(Signal::SIGABRT).map_err(|e| anyhow::anyhow!("raise: {e}"))?;
            std::process::exit(0); // unreachable
        }
        ForkResult::Parent { child } => {
            let s = waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            print_status("SIGABRT:  ", s);
        }
    }

    // --- Cases 3+4: stopped then continued ---
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            // Wait indefinitely; parent controls us via signals.
            nix::unistd::pause();
            std::process::exit(0);
        }
        ForkResult::Parent { child } => {
            let parent_pid = getpid();
            // Stop the child so we can observe WIFSTOPPED.
            nix::sys::signal::kill(child, Signal::SIGSTOP)
                .map_err(|e| anyhow::anyhow!("kill SIGSTOP: {e}"))?;
            let s = waitpid(child, Some(WaitPidFlag::WUNTRACED))
                .map_err(|e| anyhow::anyhow!("waitpid WUNTRACED: {e}"))?;
            print_status(&format!("SIGSTOP ({parent_pid}→{child}): "), s);

            // Resume child and observe WIFCONTINUED.
            nix::sys::signal::kill(child, Signal::SIGCONT)
                .map_err(|e| anyhow::anyhow!("kill SIGCONT: {e}"))?;
            let s = waitpid(child, Some(WaitPidFlag::WCONTINUED))
                .map_err(|e| anyhow::anyhow!("waitpid WCONTINUED: {e}"))?;
            print_status(&format!("SIGCONT ({parent_pid}→{child}): "), s);

            // Now terminate and reap the child.
            nix::sys::signal::kill(child, Signal::SIGTERM)
                .map_err(|e| anyhow::anyhow!("kill SIGTERM: {e}"))?;
            waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid final: {e}"))?;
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
    fn test_format_status_exited() {
        let s = format_status(WaitStatus::Exited(pid(42), 0));
        assert_eq!(s, "child 42 exited, status=0");
    }

    #[test]
    fn test_format_status_exited_nonzero() {
        let s = format_status(WaitStatus::Exited(pid(7), 127));
        assert_eq!(s, "child 7 exited, status=127");
    }

    #[test]
    fn test_format_status_signaled_no_core() {
        let s = format_status(WaitStatus::Signaled(pid(99), Signal::SIGKILL, false));
        assert_eq!(s, "child 99 killed by signal SIGKILL");
    }

    #[test]
    fn test_format_status_signaled_with_core() {
        let s = format_status(WaitStatus::Signaled(pid(5), Signal::SIGABRT, true));
        assert_eq!(s, "child 5 killed by signal SIGABRT (core dumped)");
    }

    #[test]
    fn test_format_status_stopped() {
        let s = format_status(WaitStatus::Stopped(pid(3), Signal::SIGSTOP));
        assert_eq!(s, "child 3 stopped by signal SIGSTOP");
    }

    #[test]
    fn test_format_status_continued() {
        let s = format_status(WaitStatus::Continued(pid(3)));
        assert_eq!(s, "child 3 continued");
    }

    #[test]
    fn test_format_status_still_alive() {
        let s = format_status(WaitStatus::StillAlive);
        assert_eq!(s, "child still alive (WNOHANG, no change yet)");
    }
}
