//! TLPI §63.5 — Deny `open(2)` and `openat(2)` via seccomp `SECCOMP_RET_ERRNO` `[A]`.
//!
//! Seccomp (secure computing mode) allows a process to restrict which syscalls
//! it may execute.  `SECCOMP_RET_ERRNO` causes the kernel to return a specified
//! error instead of executing the syscall.  Once the filter is loaded with
//! `prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, ...)`, it applies to all future
//! syscalls from the process and its descendants.
//!
//! This binary installs a whitelist filter (default: ALLOW) that blocks
//! `open(2)` and `openat(2)` with `EACCES`, then attempts to open `/dev/null`
//! to demonstrate the denial.
//!
//! Usage: `seccomp_deny_open`
use anyhow::{Context, Result};
use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

fn run() -> Result<()> {
    // Default action: allow all syscalls not explicitly listed.
    let mut filter =
        ScmpFilterContext::new_filter(ScmpAction::Allow).context("create seccomp filter")?;

    // Deny open(2) and openat(2) with EACCES.
    // On x86-64, glibc open(3) uses openat(2); both syscalls blocked for safety.
    let open = ScmpSyscall::from_name("open").context("syscall open")?;
    let openat = ScmpSyscall::from_name("openat").context("syscall openat")?;
    filter
        .add_rule(ScmpAction::Errno(libc::EACCES), open)
        .context("add rule open")?;
    filter
        .add_rule(ScmpAction::Errno(libc::EACCES), openat)
        .context("add rule openat")?;

    // Load the filter — from this point on, open(2)/openat(2) return EACCES.
    filter.load().context("load seccomp filter")?;

    println!("Seccomp filter loaded: open/openat → EACCES");

    // This open attempt should now fail with EACCES.
    let result = std::fs::File::open("/dev/null");
    match result {
        Err(e) if e.raw_os_error() == Some(libc::EACCES) => {
            println!("open(\"/dev/null\") blocked by seccomp (EACCES) — as expected");
        }
        Err(e) => println!("open failed with unexpected error: {e}"),
        Ok(_) => println!("open succeeded (filter may not have applied — run as unprivileged?)"),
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
    use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

    #[test]
    fn test_filter_creation_and_rule_add() {
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).unwrap();
        let open = ScmpSyscall::from_name("openat").unwrap();
        let r = filter.add_rule(ScmpAction::Errno(libc::EACCES), open);
        assert!(r.is_ok(), "add_rule should succeed: {r:?}");
    }

    #[test]
    fn test_syscall_lookup_unknown_returns_err() {
        let r = ScmpSyscall::from_name("definitely_not_a_syscall_xyz");
        assert!(r.is_err(), "unknown syscall should return Err");
    }
}
