//! TLPI §21.2 — Signal mask and `sigsetjmp`/`siglongjmp` (`sigmask_longjmp`).
//!
//! Rust has no `setjmp`/`longjmp` equivalent.  This binary demonstrates the
//! underlying concept: `sigprocmask` can explicitly save and restore the signal mask,
//! giving the same guarantee that `sigsetjmp(buf, 1)` provides in C.
//!
//! In C, `setjmp` does NOT restore the signal mask on longjmp, while `sigsetjmp`
//! with `savesigs=1` does.  The Rust idiom is to save/restore the mask explicitly.
//!
//! Usage: `sigmask_longjmp`
use anyhow::Result;
use nix::sys::signal::{SigSet, SigmaskHow, Signal, sigprocmask};

fn run() -> Result<()> {
    // Save the current mask (simulating what sigsetjmp(savesigs=1) stores).
    let mut saved = SigSet::empty();
    sigprocmask(SigmaskHow::SIG_BLOCK, None, Some(&mut saved))
        .map_err(|e| anyhow::anyhow!("sigprocmask save: {e}"))?;
    println!("Saved signal mask (simulating sigsetjmp with savesigs=1)");

    // Block SIGUSR1 (simulating work done in the protected section).
    let mut block = SigSet::empty();
    block.add(Signal::SIGUSR1);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&block), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask block: {e}"))?;
    println!("SIGUSR1 is now blocked");

    // Simulate "siglongjmp": restore the saved mask.
    sigprocmask(SigmaskHow::SIG_SETMASK, Some(&saved), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask restore: {e}"))?;

    // Verify SIGUSR1 is no longer blocked.
    let mut current = SigSet::empty();
    sigprocmask(SigmaskHow::SIG_BLOCK, None, Some(&mut current))
        .map_err(|e| anyhow::anyhow!("sigprocmask query: {e}"))?;

    let still_blocked = current.contains(Signal::SIGUSR1);
    println!(
        "After restore: SIGUSR1 blocked={still_blocked} \
         (sigsetjmp/siglongjmp restores mask; plain setjmp/longjmp does not)"
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
