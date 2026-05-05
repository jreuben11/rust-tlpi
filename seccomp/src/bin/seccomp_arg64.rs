//! TLPI §63.5 — Filter on a 64-bit argument value: block `kill(2)` when signal == SIGKILL `[A]`.
//!
//! Demonstrates seccomp argument filtering against an exact value rather than a bitmask.
//! The filter allows all syscalls by default but denies `kill(2)` when the signal argument
//! is exactly `SIGKILL` (9), returning `EPERM`.  Other signals pass through normally.
//!
//! Before installing the filter, a `SIGTERM` signal handler is installed (via `nix::sys::signal`)
//! so that `kill(getpid(), SIGTERM)` does not terminate the process during the demo.
//!
//! Note: on x86-64, `kill(pid, sig)` has sig as argument index 1 (zero-indexed).
//!
//! Usage: `seccomp_arg64`
use anyhow::{Context, Result};
use libseccomp::{ScmpAction, ScmpArgCompare, ScmpCompareOp, ScmpFilterContext, ScmpSyscall};
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::getpid;

fn run() -> Result<()> {
    // Install a no-op handler for SIGTERM so kill(getpid(), SIGTERM) doesn't kill us.
    // SIG_IGN is the safest choice; it survives across filter load.
    let sa_ignore = SigAction::new(SigHandler::SigIgn, SaFlags::empty(), SigSet::empty());
    // SAFETY: sigaction is async-signal-safe; we do not install a Rust closure.
    unsafe { sigaction(Signal::SIGTERM, &sa_ignore) }.context("sigaction SIGTERM")?;

    let mut filter =
        ScmpFilterContext::new_filter(ScmpAction::Allow).context("create seccomp filter")?;

    // Block kill(2) only when signal argument == SIGKILL (9).
    // kill(pid_t pid, int sig) — sig is the second argument, index 1.
    let kill_sc = ScmpSyscall::from_name("kill").context("syscall kill")?;
    filter
        .add_rule_conditional(
            ScmpAction::Errno(libc::EPERM),
            kill_sc,
            &[ScmpArgCompare::new(
                1,
                ScmpCompareOp::Equal,
                libc::SIGKILL as u64,
            )],
        )
        .context("add kill SIGKILL rule")?;

    // Load the filter — from this point kill(anything, SIGKILL) returns EPERM.
    filter.load().context("load seccomp filter")?;

    println!("Seccomp filter loaded: kill(pid, SIGKILL) → EPERM");

    // SIGTERM: should succeed (handler installed above ignores it).
    let pid = getpid();
    match nix::sys::signal::kill(pid, Signal::SIGTERM) {
        Ok(()) => println!("kill(getpid(), SIGTERM) succeeded — as expected"),
        Err(e) => println!("kill(getpid(), SIGTERM) failed unexpectedly: {e}"),
    }

    // SIGKILL: should return EPERM (blocked by seccomp filter).
    match nix::sys::signal::kill(pid, Signal::SIGKILL) {
        Err(nix::errno::Errno::EPERM) => {
            println!("kill(getpid(), SIGKILL) blocked by seccomp (EPERM) — as expected");
        }
        Err(e) => println!("kill(getpid(), SIGKILL) failed with unexpected error: {e}"),
        Ok(()) => println!("kill(getpid(), SIGKILL) succeeded (filter may not have applied)"),
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use libseccomp::{ScmpAction, ScmpArgCompare, ScmpCompareOp, ScmpFilterContext, ScmpSyscall};

    #[test]
    fn test_filter_creation_without_load() {
        // Build filter with conditional rule; do not call .load() to avoid modifying process state.
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).unwrap();
        let kill_sc = ScmpSyscall::from_name("kill").unwrap();
        let r = filter.add_rule_conditional(
            ScmpAction::Errno(libc::EPERM),
            kill_sc,
            &[ScmpArgCompare::new(
                1,
                ScmpCompareOp::Equal,
                libc::SIGKILL as u64,
            )],
        );
        assert!(r.is_ok(), "add_rule_conditional should succeed: {r:?}");
    }

    #[test]
    fn test_arg_equality_comparison_construction() {
        // Verify an equality comparator on arg index 1 with SIGKILL (9) can be built.
        let cmp = ScmpArgCompare::new(1, ScmpCompareOp::Equal, libc::SIGKILL as u64);
        // Re-construct with same values to check structural equality.
        let cmp2 = ScmpArgCompare::new(1, ScmpCompareOp::Equal, libc::SIGKILL as u64);
        assert_eq!(cmp, cmp2);
    }

    #[test]
    fn test_sigkill_value_is_9() {
        // SIGKILL is required to be 9 on all Linux platforms (POSIX mandate).
        assert_eq!(libc::SIGKILL, 9);
    }
}
