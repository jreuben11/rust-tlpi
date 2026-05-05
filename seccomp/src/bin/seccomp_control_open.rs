//! TLPI §63.5 — Conditionally allow `open(2)` based on access-mode flags `[A]`.
//!
//! Unlike a blanket deny, this filter inspects the `flags` argument at the BPF level:
//! `O_RDONLY` (flags & `O_ACCMODE` == 0) opens are allowed; any write-mode open
//! (`O_WRONLY` or `O_RDWR`, i.e. flags & `O_ACCMODE` != 0) is blocked with `EACCES`.
//!
//! Key implementation detail: on x86-64, glibc uses `openat(2)` — flags is argument
//! index 2 (zero-indexed: dirfd=0, pathname=1, flags=2).  For the legacy `open(2)`
//! syscall, flags is argument index 1.  Both are filtered here for completeness.
//!
//! Usage: `seccomp_control_open`
use std::fs::OpenOptions;

use anyhow::{Context, Result};
use libseccomp::{ScmpAction, ScmpArgCompare, ScmpCompareOp, ScmpFilterContext, ScmpSyscall};

fn run() -> Result<()> {
    let mut filter =
        ScmpFilterContext::new_filter(ScmpAction::Allow).context("create seccomp filter")?;

    let open = ScmpSyscall::from_name("open").context("syscall open")?;
    let openat = ScmpSyscall::from_name("openat").context("syscall openat")?;

    // O_ACCMODE = 0x3 covers both O_WRONLY (1) and O_RDWR (2).
    // MaskedEqual(mask, datum): deny if (arg & mask) == datum, but we need !=0.
    // libseccomp doesn't have a masked-not-equal; instead add two rules: one for
    // O_WRONLY and one for O_RDWR — both use MaskedEqual(O_ACCMODE, value).
    let o_accmode = libc::O_ACCMODE as u64;
    let o_wronly = libc::O_WRONLY as u64;
    let o_rdwr = libc::O_RDWR as u64;

    // For open(2): flags is arg[1].
    filter
        .add_rule_conditional(
            ScmpAction::Errno(libc::EACCES),
            open,
            &[ScmpArgCompare::new(
                1,
                ScmpCompareOp::MaskedEqual(o_accmode),
                o_wronly,
            )],
        )
        .context("add open O_WRONLY rule")?;
    filter
        .add_rule_conditional(
            ScmpAction::Errno(libc::EACCES),
            open,
            &[ScmpArgCompare::new(
                1,
                ScmpCompareOp::MaskedEqual(o_accmode),
                o_rdwr,
            )],
        )
        .context("add open O_RDWR rule")?;

    // For openat(2): flags is arg[2] (dirfd=0, pathname=1, flags=2).
    filter
        .add_rule_conditional(
            ScmpAction::Errno(libc::EACCES),
            openat,
            &[ScmpArgCompare::new(
                2,
                ScmpCompareOp::MaskedEqual(o_accmode),
                o_wronly,
            )],
        )
        .context("add openat O_WRONLY rule")?;
    filter
        .add_rule_conditional(
            ScmpAction::Errno(libc::EACCES),
            openat,
            &[ScmpArgCompare::new(
                2,
                ScmpCompareOp::MaskedEqual(o_accmode),
                o_rdwr,
            )],
        )
        .context("add openat O_RDWR rule")?;

    // Load filter — from here, write-mode opens return EACCES.
    filter.load().context("load seccomp filter")?;

    println!("Seccomp filter loaded: write-mode open/openat → EACCES");

    // O_RDONLY open should succeed.
    match std::fs::File::open("/etc/passwd") {
        Ok(_) => println!("open(\"/etc/passwd\", O_RDONLY) succeeded — as expected"),
        Err(e) => println!("open(\"/etc/passwd\", O_RDONLY) failed unexpectedly: {e}"),
    }

    // O_WRONLY open should be blocked.
    match OpenOptions::new().write(true).open("/tmp/test_seccomp_co") {
        Err(e) if e.raw_os_error() == Some(libc::EACCES) => {
            println!(
                "open(\"/tmp/test_seccomp_co\", O_WRONLY) blocked by seccomp (EACCES) — as expected"
            );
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
    use libseccomp::{ScmpAction, ScmpArgCompare, ScmpCompareOp, ScmpFilterContext, ScmpSyscall};

    #[test]
    fn test_filter_creation_without_load() {
        // Build the filter structure without calling .load() — safe to run under llvm-cov.
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).unwrap();
        let openat = ScmpSyscall::from_name("openat").unwrap();
        let o_accmode = libc::O_ACCMODE as u64;
        let o_wronly = libc::O_WRONLY as u64;
        let r = filter.add_rule_conditional(
            ScmpAction::Errno(libc::EACCES),
            openat,
            &[ScmpArgCompare::new(
                2,
                ScmpCompareOp::MaskedEqual(o_accmode),
                o_wronly,
            )],
        );
        assert!(r.is_ok(), "add_rule_conditional should succeed: {r:?}");
    }

    #[test]
    fn test_arg_compare_masked_equal_construction() {
        // Verify the MaskedEqual comparator is constructed with the right values.
        let cmp = ScmpArgCompare::new(
            2,
            ScmpCompareOp::MaskedEqual(libc::O_ACCMODE as u64),
            libc::O_WRONLY as u64,
        );
        // Simply verify we can construct it; the internal repr is opaque.
        let _ = cmp;
    }

    #[test]
    fn test_action_errno_eacces() {
        let action = ScmpAction::Errno(libc::EACCES);
        // ScmpAction::Errno carries the errno; verify round-trip equality.
        assert_eq!(action, ScmpAction::Errno(libc::EACCES));
    }
}
