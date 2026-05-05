//! TLPI §44.5 — Long-running `init` placeholder for PID namespaces `[A]`.
//!
//! When a process is the init (PID 1) of a PID namespace, the kernel keeps the
//! namespace alive as long as that process lives.  If PID 1 exits, every other
//! process in the namespace receives `SIGKILL` and the namespace is destroyed.
//!
//! This binary acts as a PID-namespace init that:
//!   1. Reaps any zombie children (using `WNOHANG` in a poll loop).
//!   2. Sleeps indefinitely — it never exits voluntarily — so the namespace
//!      stays alive long enough for other processes to join via `setns(2)` or
//!      to be started by `ns_child_exec`.
//!
//! Contrast with `simple_init`, which exits once all children are gone.
//! `pidns_init_sleep` is useful as a long-lived PID 1 placeholder in
//! container-testing scenarios.
//!
//! `[A]` — run as PID 1 inside a new PID namespace (e.g. via `ns_child_exec --pid`).
//!
//! Usage: `pidns_init_sleep`
use nix::sys::wait::{WaitStatus, waitpid};
use nix::unistd::Pid;

fn run() {
    let pid = rustix::process::getpid();
    println!("pidns_init_sleep: PID={pid}");
    if pid.as_raw_nonzero().get() != 1 {
        eprintln!("Warning: not PID 1 (PID={pid}); run via ns_child_exec --pid");
    }

    loop {
        // Non-blocking reap: collect any zombies that appeared since last iteration.
        loop {
            match waitpid(
                Pid::from_raw(-1),
                Some(nix::sys::wait::WaitPidFlag::WNOHANG),
            ) {
                Ok(WaitStatus::Exited(child, code)) => {
                    println!("init: child {child} exited (code={code})");
                }
                Ok(WaitStatus::Signaled(child, sig, _)) => {
                    println!("init: child {child} killed by {sig}");
                }
                Ok(WaitStatus::StillAlive) | Err(nix::errno::Errno::ECHILD) => break,
                Ok(_) => {}
                Err(e) => {
                    eprintln!("init: waitpid error: {e}");
                    break;
                }
            }
        }

        // Sleep 1 second between reap rounds.
        // SAFETY: pause() / sleep() are async-signal-safe; fine in a single-threaded init.
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn main() {
    run();
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_get_pid_works() {
        let pid = rustix::process::getpid();
        assert!(pid.as_raw_nonzero().get() > 0);
    }

    #[test]
    fn test_waitpid_wnohang_no_children() {
        // WNOHANG on a process with no children returns ECHILD.
        use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
        use nix::unistd::Pid;
        match waitpid(Pid::from_raw(-1), Some(WaitPidFlag::WNOHANG)) {
            Ok(WaitStatus::StillAlive) | Err(nix::errno::Errno::ECHILD) => {}
            other => panic!("unexpected waitpid result: {other:?}"),
        }
    }
}
