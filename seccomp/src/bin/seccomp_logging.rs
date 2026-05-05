//! TLPI §63.5 — Log seccomp filter violations via `SECCOMP_RET_LOG`.
//!
//! `SECCOMP_RET_LOG` (Linux 4.14+) allows a syscall to proceed normally while
//! logging it to the kernel audit log (visible via `/proc/sys/kernel/seccomp/actions_logged`
//! and `auditd`).  This is useful for testing filters before switching to
//! `SECCOMP_RET_ERRNO` or `SECCOMP_RET_KILL`.
//!
//! This binary logs `getuid(2)` calls to the kernel audit ring buffer without
//! blocking them, then calls `getuid(2)` so the entry appears.
//!
//! Usage: `seccomp_logging`
use anyhow::{Context, Result};
use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

fn run() -> Result<()> {
    let mut filter =
        ScmpFilterContext::new_filter(ScmpAction::Allow).context("create seccomp filter")?;

    // Log getuid(2) — syscall still succeeds but kernel writes audit record.
    let getuid = ScmpSyscall::from_name("getuid").context("syscall getuid")?;
    filter
        .add_rule(ScmpAction::Log, getuid)
        .context("add log rule")?;

    filter.load().context("load seccomp filter")?;
    println!("Filter loaded: getuid(2) will be logged to kernel audit ring");

    // Trigger the logged syscall.
    // SAFETY: getuid(2) is always safe to call; the filter logs it without blocking.
    let uid = unsafe { libc::getuid() };
    println!("getuid() = {uid}  (check dmesg/auditd for seccomp log entry)");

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
    fn test_log_action_rule_add() {
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).unwrap();
        let getuid = ScmpSyscall::from_name("getuid").unwrap();
        let r = filter.add_rule(ScmpAction::Log, getuid);
        assert!(r.is_ok(), "Log rule should be addable: {r:?}");
    }
}
