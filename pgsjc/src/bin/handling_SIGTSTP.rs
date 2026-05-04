//! TLPI §34.6 — correct `SIGTSTP` handler pattern: catch, suspend, then resume.
//!
//! Simply catching `SIGTSTP` and returning from the handler does NOT suspend the process
//! — the job-control suspension only happens if the process actually stops. The canonical
//! pattern is: (1) reset disposition to `SIG_DFL`, (2) `raise(SIGTSTP)` to generate the
//! signal again (it stays pending while blocked during handler execution), (3) unblock
//! `SIGTSTP` — the process stops immediately, (4) execution resumes in the handler when
//! `SIGCONT` is received, (5) restore the signal mask and reinstall the handler.
//! The errno save/restore is necessary because async-signal handlers share the per-thread
//! `errno` value with the interrupted code.
//!
//! Usage: `handling_SIGTSTP`  (then press Ctrl-Z to stop and `fg` to resume)
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, sigaction, sigprocmask,
};

extern "C" fn tstp_handler(_sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    // SAFETY: __errno_location is async-signal-safe on Linux.
    let saved_errno = unsafe { *libc::__errno_location() };

    eprintln!("Caught SIGTSTP");

    // Reset to SIG_DFL so the pending SIGTSTP actually suspends the process.
    // Uses nix SigHandler::SigDfl instead of libc::signal(SIG_DFL).
    unsafe {
        sigaction(
            Signal::SIGTSTP,
            &SigAction::new(SigHandler::SigDfl, SaFlags::empty(), SigSet::empty()),
        )
    }
    .ok();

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

    // If a process is started with SIGTSTP ignored (e.g. by a shell that redirects stdin),
    // installing a handler would change semantics — the standard convention is to leave it ignored.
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
        // pause(2) suspends until any signal arrives; always returns with EINTR.
        nix::unistd::pause();
        println!("Main");
    }
}
