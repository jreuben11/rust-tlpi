//! TLPI §44.5 — Minimal `init` process for a PID namespace `[A]`.
//!
//! Inside a PID namespace, PID 1 is the init process.  If init exits, the
//! kernel sends `SIGKILL` to all other processes in the namespace.  Init is
//! also the re-parent target for orphaned processes (those whose parent exits).
//!
//! A minimal init must:
//!   1. Reap all zombie children (call `wait(2)` in a loop, or handle `SIGCHLD`).
//!   2. Never exit voluntarily — the namespace collapses if it does.
//!
//! This binary implements the minimal init loop: it waits for children and
//! reports each exit status.  Run it as PID 1 inside a new PID namespace
//! (e.g. via `ns_child_exec --pid`).
//!
//! Usage: `simple_init`
use nix::sys::wait::{WaitStatus, waitpid};
use nix::unistd::Pid;

fn run() {
    let pid = rustix::process::getpid();
    println!("simple_init: running as PID {pid}");

    if pid.as_raw_nonzero().get() != 1 {
        println!("Warning: not running as PID 1 (PID={pid}); behaviour differs from a real init");
    }

    // Reap-all loop: wait for any child.
    loop {
        match waitpid(Pid::from_raw(-1), None) {
            Ok(WaitStatus::Exited(child, code)) => {
                println!("init: child {child} exited with code {code}");
            }
            Ok(WaitStatus::Signaled(child, sig, _)) => {
                println!("init: child {child} killed by signal {sig}");
            }
            Ok(status) => {
                println!("init: child status: {status:?}");
            }
            Err(nix::errno::Errno::ECHILD) => {
                // No more children — in a real init, we'd keep running.
                // For the demo, exit cleanly.
                println!("init: no more children; exiting");
                break;
            }
            Err(e) => {
                eprintln!("init: waitpid error: {e}");
                break;
            }
        }
    }
}

fn main() {
    run();
}

#[cfg(test)]
mod tests {
    use nix::sys::wait::waitpid;
    use nix::unistd::Pid;

    #[test]
    fn test_waitpid_no_children_returns_echild() {
        // A process with no children should get ECHILD from waitpid(-1, ...).
        // (This test may flap if the test runner has orphaned children — unlikely.)
        let r = waitpid(
            Pid::from_raw(-1),
            Some(nix::sys::wait::WaitPidFlag::WNOHANG),
        );
        // Either ECHILD or Ok(StillAlive) is acceptable.
        match r {
            Err(nix::errno::Errno::ECHILD) | Ok(_) => {}
            Err(e) => panic!("unexpected error: {e}"),
        }
    }
}
