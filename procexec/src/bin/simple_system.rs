//! TLPI §27.7 — Minimal `system(3)` implementation without signal handling.
//!
//! The simplest possible `system()` is just fork + execl(/bin/sh, -c, cmd) +
//! waitpid. This is safe for single-threaded programs with no SIGCHLD handler,
//! but breaks in two ways when signals are involved:
//!
//! 1. If the caller has installed a `SIGCHLD` handler, `waitpid` in this
//!    implementation may collect the wrong child's exit status.
//! 2. If the user presses Ctrl-C while the shell command is running, `SIGINT`
//!    is sent to both the parent and the child — the parent may exit when the
//!    user only intended to interrupt the sub-command.
//!
//! See `system.rs` for the POSIX-correct implementation with signal masking.
//!
//! Key syscalls: `fork(2)`, `execve(2)`, `waitpid(2)`.
//!
//! Usage: `simple_system <shell-command>`
use std::ffi::CString;

use anyhow::Result;
use nix::sys::wait::waitpid;
use nix::unistd::{ForkResult, execv, fork};

fn simple_system(command: &str) -> Result<i32> {
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            let sh = CString::new("/bin/sh").unwrap();
            let argv = [
                CString::new("sh").unwrap(),
                CString::new("-c").unwrap(),
                CString::new(command).map_err(|e| anyhow::anyhow!("{e}"))?,
            ];
            // execv replaces child image with /bin/sh running the command.
            execv(&sh, &argv).ok();
            // Only reached if execv fails; 127 is the POSIX "could not exec shell" code.
            unsafe { libc::_exit(127) };
        }
        ForkResult::Parent { child } => {
            let status =
                waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            Ok(match status {
                nix::sys::wait::WaitStatus::Exited(_, code) => code,
                _ => -1,
            })
        }
    }
}

fn main() -> Result<()> {
    let cmd = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("Usage: simple_system <command>"))?;

    let status = simple_system(&cmd)?;
    println!("system() returned status={status}");
    Ok(())
}
