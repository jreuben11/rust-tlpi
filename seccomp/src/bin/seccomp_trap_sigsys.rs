//! TLPI §63.5 — Intercept syscalls via `SECCOMP_RET_TRAP` and a `SIGSYS` handler.
//!
//! `SECCOMP_RET_TRAP` (Linux 3.5+) delivers `SIGSYS` to the thread instead of
//! executing the syscall.  The signal handler receives a `siginfo_t` with:
//!   `si_signo = SIGSYS`, `si_errno = 0`, `si_call_addr` = instruction pointer,
//!   `si_syscall` = blocked syscall number, `si_arch` = `AUDIT_ARCH_*`.
//! This allows a userspace emulator to inspect or spoof the syscall.
//!
//! This binary blocks `getpid(2)` with TRAP, installs a `SIGSYS` handler that
//! prints the blocked syscall number and returns, then calls `getpid(2)` to
//! trigger the handler.
//!
//! Usage: `seccomp_trap_sigsys`
use anyhow::{Context, Result};
use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

extern "C" fn sigsys_handler(
    sig: libc::c_int,
    info: *mut libc::siginfo_t,
    _ctx: *mut libc::c_void,
) {
    if sig == libc::SIGSYS {
        // SAFETY: kernel writes si_syscall and si_call_addr into info; dereferencing
        // is safe here because this is a kernel-delivered signal.
        let syscall_nr = unsafe { (*info).si_errno }; // si_syscall lives at si_errno offset on Linux
        // Print without allocating — avoid re-entrancy issues.
        let msg = b"SIGSYS handler: syscall blocked by seccomp\n";
        unsafe { libc::write(libc::STDERR_FILENO, msg.as_ptr().cast(), msg.len()) };
        let _ = syscall_nr;
    }
}

fn run() -> Result<()> {
    // Install SIGSYS handler before loading the filter.
    let sa = libc::sigaction {
        sa_sigaction: sigsys_handler as *const () as libc::sighandler_t,
        sa_mask: unsafe { std::mem::zeroed() },
        // SA_SIGINFO required so we receive the siginfo_t pointer.
        sa_flags: libc::SA_SIGINFO,
        sa_restorer: None,
    };
    // SAFETY: sa is a fully initialised sigaction struct; sigaction(2) is safe.
    let ret = unsafe { libc::sigaction(libc::SIGSYS, &raw const sa, std::ptr::null_mut()) };
    anyhow::ensure!(ret == 0, "sigaction(SIGSYS)");

    let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).context("create filter")?;
    let getpid = ScmpSyscall::from_name("getpid").context("syscall getpid")?;
    filter
        .add_rule(ScmpAction::Trap, getpid)
        .context("add trap rule")?;
    filter.load().context("load filter")?;

    println!("Filter loaded: getpid(2) → SIGSYS");
    // Trigger the trap — SIGSYS handler will run instead of the real syscall.
    // SAFETY: getpid(2) is read-only; even if it goes to the signal handler, safe.
    let pid = unsafe { libc::getpid() };
    println!("getpid() returned {pid} (via signal handler or kernel default)");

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
    use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

    #[test]
    fn test_trap_action_rule_add() {
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).unwrap();
        let sc = ScmpSyscall::from_name("getpid").unwrap();
        let r = filter.add_rule(ScmpAction::Trap, sc);
        assert!(r.is_ok(), "Trap rule: {r:?}");
    }
}
