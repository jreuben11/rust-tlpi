//! TLPI §34.6 — correct `SIGTSTP` handler: suspend then resume.
//!
//! Demonstrates the standard pattern for catching SIGTSTP: reset to `SIG_DFL`,
//! re-raise SIGTSTP (which becomes pending), unblock it (process suspends),
//! then on SIGCONT re-establish the handler.
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, sigaction, sigprocmask,
};

extern "C" fn tstp_handler(_sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    // SAFETY: __errno_location is async-signal-safe on Linux.
    let saved_errno = unsafe { *libc::__errno_location() };

    eprintln!("Caught SIGTSTP");

    // Reset to SIG_DFL so the pending SIGTSTP actually suspends the process.
    // SAFETY: SIG_DFL is a valid signal disposition.
    unsafe { libc::signal(libc::SIGTSTP, libc::SIG_DFL) };

    // Generate a SIGTSTP; it stays pending while SIGTSTP is blocked (it is
    // blocked during signal handler execution).
    nix::sys::signal::raise(Signal::SIGTSTP).ok();

    // Unblock SIGTSTP — the pending signal immediately suspends the process.
    let mut tstp_mask = SigSet::empty();
    tstp_mask.add(Signal::SIGTSTP);
    let mut prev_mask = SigSet::empty();
    sigprocmask(
        SigmaskHow::SIG_UNBLOCK,
        Some(&tstp_mask),
        Some(&mut prev_mask),
    )
    .ok();

    // ── Execution resumes here after SIGCONT ─────────────────────────────────

    // Reblock SIGTSTP to restore the mask as it was before this handler ran.
    sigprocmask(SigmaskHow::SIG_SETMASK, Some(&prev_mask), None).ok();

    // Reinstall this handler so the next SIGTSTP is caught.
    let sa = SigAction::new(
        SigHandler::Handler(tstp_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: tstp_handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGTSTP, &sa) }.ok();

    eprintln!("Exiting SIGTSTP handler");

    // SAFETY: __errno_location is async-signal-safe on Linux.
    unsafe { *libc::__errno_location() = saved_errno };
}

fn main() {
    // Query current SIGTSTP disposition WITHOUT changing it.
    // nix's sigaction always installs, so use raw libc with a null new-action ptr.
    let mut old_sa: libc::sigaction = unsafe { std::mem::zeroed() };
    // SAFETY: null newact ptr means query-only; old_sa is a valid out-param.
    unsafe { libc::sigaction(libc::SIGTSTP, std::ptr::null(), &raw mut old_sa) };

    // Only install handler if SIGTSTP is not already ignored.
    if old_sa.sa_sigaction != libc::SIG_IGN {
        let sa = SigAction::new(
            SigHandler::Handler(tstp_handler),
            SaFlags::SA_RESTART,
            SigSet::empty(),
        );
        // SAFETY: tstp_handler is a valid C-callable function.
        unsafe { sigaction(Signal::SIGTSTP, &sa) }.expect("sigaction SIGTSTP");
    }

    loop {
        // SAFETY: libc::pause() has no nix/rustix wrapper.
        unsafe { libc::pause() };
        println!("Main");
    }
}
