//! TLPI §27.7 — POSIX-correct `system(3)` implementation with signal masking.
//!
//! A correct `system()` must handle three signal-related concerns:
//!
//! 1. **Block `SIGCHLD`** before fork: prevents the caller's own SIGCHLD handler
//!    from reaping the child we are waiting for, leaving `waitpid` to hang.
//!
//! 2. **Ignore `SIGINT` and `SIGQUIT`** in the parent during child execution:
//!    so pressing Ctrl-C kills only the shell command, not the caller.
//!
//! 3. **Restore** signal dispositions and mask after the child exits, regardless
//!    of whether the child succeeded or not.
//!
//! The child must restore `SIGINT`/`SIGQUIT` to `SIG_DFL` (unless the caller had
//! already ignored them before calling `system`) and restore the original mask so
//! the shell receives signals as expected.
//!
//! Key syscalls: `fork(2)`, `execve(2)`, `waitpid(2)`, `sigaction(2)`, `sigprocmask(2)`.
//!
//! Usage: `system <shell-command>`
use std::ffi::CString;

use anyhow::Result;
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, sigaction, sigprocmask,
};
use nix::sys::wait::waitpid;
use nix::unistd::{ForkResult, execv, fork};

fn my_system(command: &str) -> Result<i32> {
    let mut block_mask = SigSet::empty();
    block_mask.add(Signal::SIGCHLD);

    // Block SIGCHLD and ignore SIGINT/SIGQUIT before fork so no race between
    // fork and the signal-manipulation steps below.
    let mut orig_mask = SigSet::empty();
    sigprocmask(
        SigmaskHow::SIG_BLOCK,
        Some(&block_mask),
        Some(&mut orig_mask),
    )
    .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    let sa_ign = SigAction::new(SigHandler::SigIgn, SaFlags::empty(), SigSet::empty());
    let sa_dfl = SigAction::new(SigHandler::SigDfl, SaFlags::empty(), SigSet::empty());

    // SAFETY: installing SIG_IGN and SIG_DFL handlers is always safe.
    let sa_orig_int = unsafe { sigaction(Signal::SIGINT, &sa_ign) }
        .map_err(|e| anyhow::anyhow!("sigaction SIGINT: {e}"))?;
    let sa_orig_quit = unsafe { sigaction(Signal::SIGQUIT, &sa_ign) }
        .map_err(|e| anyhow::anyhow!("sigaction SIGQUIT: {e}"))?;

    // SAFETY: single-threaded; no mutexes held across fork.
    let result = match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            // Restore SIGINT/SIGQUIT to default if they were not ignored before
            // system() was called (so the shell receives them normally).
            if sa_orig_int.handler() != SigHandler::SigIgn {
                // SAFETY: installing SIG_DFL is always safe.
                unsafe { sigaction(Signal::SIGINT, &sa_dfl) }.ok();
            }
            if sa_orig_quit.handler() != SigHandler::SigIgn {
                // SAFETY: installing SIG_DFL is always safe.
                unsafe { sigaction(Signal::SIGQUIT, &sa_dfl) }.ok();
            }
            // Restore the caller's original signal mask in the child.
            sigprocmask(SigmaskHow::SIG_SETMASK, Some(&orig_mask), None).ok();

            let sh = CString::new("/bin/sh").unwrap();
            let argv = [
                CString::new("sh").unwrap(),
                CString::new("-c").unwrap(),
                CString::new(command).unwrap(),
            ];
            execv(&sh, &argv).ok();
            unsafe { libc::_exit(127) };
        }
        ForkResult::Parent { child } => {
            // Wait specifically for our child (not any other child of the caller).
            // Loop on EINTR: the signal was caught and SA_RESTART is not set for waitpid.
            let status_val = loop {
                match waitpid(child, None) {
                    Ok(s) => {
                        break match s {
                            nix::sys::wait::WaitStatus::Exited(_, code) => code,
                            _ => -1,
                        };
                    }
                    Err(nix::errno::Errno::EINTR) => {} // interrupted; retry
                    Err(e) => return Err(anyhow::anyhow!("waitpid: {e}")),
                }
            };
            Ok(status_val)
        }
    };

    // Restore signal mask and dispositions regardless of fork/wait outcome.
    sigprocmask(SigmaskHow::SIG_SETMASK, Some(&orig_mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask restore: {e}"))?;
    // SAFETY: restoring previously saved signal actions is always safe.
    unsafe { sigaction(Signal::SIGINT, &sa_orig_int) }
        .map_err(|e| anyhow::anyhow!("sigaction restore SIGINT: {e}"))?;
    unsafe { sigaction(Signal::SIGQUIT, &sa_orig_quit) }
        .map_err(|e| anyhow::anyhow!("sigaction restore SIGQUIT: {e}"))?;

    result
}

fn main() -> Result<()> {
    let cmd = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("Usage: system <command>"))?;

    let status = my_system(&cmd)?;
    println!("system() returned status={status}");
    Ok(())
}
