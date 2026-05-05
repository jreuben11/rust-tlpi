//! TLPI §24.5 — Synchronize parent and child after `fork(2)` using signals.
//!
//! After fork, neither parent nor child can reliably assume who runs first.
//! Signals provide an atomic synchronization primitive: block the signal before
//! fork so neither process misses it, then use `sigsuspend(2)` to atomically
//! unblock and wait. This binary demonstrates the one-shot pattern:
//!
//! 1. Parent blocks `SIGUSR1` and installs a no-op handler.
//! 2. Parent forks.
//! 3. Child does its initialisation work, then signals parent via `SIGUSR1`.
//! 4. Parent uses `sigsuspend` with an empty mask (all unblocked) to wait for
//!    the signal atomically — avoids the TOCTTOU race of `sigprocmask + pause`.
//! 5. Parent proceeds once notified; restores the original signal mask.
//!
//! Key syscalls: `fork(2)`, `kill(2)`, `sigprocmask(2)`, `sigsuspend(2)`.
//!
//! Usage: `fork_sig_sync`
use anyhow::Result;
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, sigaction, sigprocmask,
};
use nix::sys::wait::waitpid;
use nix::unistd::{ForkResult, fork, getpid, getppid};

#[allow(clippy::missing_const_for_fn)] // extern "C" fn ABI prevents const
extern "C" fn handler(_sig: i32) {}

fn main() -> Result<()> {
    let mut block_mask = SigSet::empty();
    block_mask.add(Signal::SIGUSR1);

    // Block SIGUSR1 before fork so the child's signal is not lost if the
    // child runs and signals before the parent reaches sigsuspend.
    let mut orig_mask = SigSet::empty();
    sigprocmask(
        SigmaskHow::SIG_BLOCK,
        Some(&block_mask),
        Some(&mut orig_mask),
    )
    .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    // Install a no-op handler so SIGUSR1 interrupts sigsuspend rather than
    // being discarded (default action for SIGUSR1 is termination).
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: handler is a no-op — always async-signal-safe.
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            println!("[child] PID={} doing work", getpid());
            // Signal parent that child has completed its initialisation.
            nix::sys::signal::kill(getppid(), Signal::SIGUSR1)
                .map_err(|e| anyhow::anyhow!("kill: {e}"))?;
            println!("[child] signalled parent; exiting");
            unsafe { libc::_exit(0) };
        }
        ForkResult::Parent { child } => {
            println!("[parent] PID={} waiting for child signal", getpid());
            // Atomically unblock all signals and suspend until one arrives.
            // This avoids the race between sigprocmask(SIG_UNBLOCK) + pause().
            let empty = SigSet::empty();
            match empty.suspend() {
                Ok(()) | Err(nix::errno::Errno::EINTR) => {}
                Err(e) => return Err(anyhow::anyhow!("sigsuspend: {e}")),
            }
            println!("[parent] got signal from child; proceeding");
            // Restore original mask so callers see the expected mask state.
            sigprocmask(SigmaskHow::SIG_SETMASK, Some(&orig_mask), None)
                .map_err(|e| anyhow::anyhow!("sigprocmask restore: {e}"))?;
            waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
    use nix::sys::wait::WaitStatus;
    use nix::unistd::{ForkResult, fork};

    #[test]
    fn test_handler_is_installed_and_signal_delivered() {
        // Install handler, raise SIGUSR1 to self, verify it was received.
        static RECEIVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

        extern "C" fn set_flag(_: libc::c_int) {
            RECEIVED.store(true, std::sync::atomic::Ordering::SeqCst);
        }

        let sa = SigAction::new(
            SigHandler::Handler(set_flag),
            SaFlags::empty(),
            SigSet::empty(),
        );
        // SAFETY: handler only sets an atomic flag — async-signal-safe.
        unsafe { sigaction(Signal::SIGUSR1, &sa) }.unwrap();
        nix::sys::signal::raise(Signal::SIGUSR1).unwrap();
        assert!(RECEIVED.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn test_fork_child_exits_zero() {
        // Verify fork/exit pattern: child exits with status 0.
        // SAFETY: single-threaded test; no mutexes held across fork.
        let child = match unsafe { fork() }.unwrap() {
            ForkResult::Child => unsafe { libc::_exit(0) },
            ForkResult::Parent { child } => child,
        };
        let status = nix::sys::wait::waitpid(child, None).unwrap();
        assert!(matches!(status, WaitStatus::Exited(_, 0)));
    }
}
