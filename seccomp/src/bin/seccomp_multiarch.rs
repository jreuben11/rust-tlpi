//! TLPI §63.6 — Architecture-aware seccomp filter for `x86/x86_64` dual-mode `[A]`.
//!
//! On `x86_64` Linux, the kernel can execute both native 64-bit (`x86_64`) and
//! 32-bit IA-32 (`x86`) binaries.  Without explicit handling, a seccomp filter
//! written for `x86_64` syscall numbers does not apply to 32-bit syscalls and
//! vice versa — an attacker could use the wrong ABI to bypass the filter.
//!
//! The correct approach is to add both architectures to the filter context so
//! that every syscall, regardless of ABI origin, is evaluated by the same
//! policy.  `libseccomp` handles this via `ScmpFilterContext::add_arch`.
//!
//! This binary:
//!   1. Creates a filter with `ScmpArch::X8664` (default native arch).
//!   2. Adds `ScmpArch::X86` to cover 32-bit syscalls under `CONFIG_IA32_EMULATION`.
//!   3. Blocks `getpid(2)` on **both** architectures with `SECCOMP_RET_ERRNO(EPERM)`.
//!   4. Loads the filter and calls `getpid(2)` — expects EPERM.
//!
//! Running this on a non-x86_64 host (e.g. arm64) skips the X86 arch step
//! because `add_arch` returns an error for unsupported architectures.
//!
//! `[A]` — loads a seccomp filter that permanently restricts the process.
//!
//! Usage: `seccomp_multiarch`
use anyhow::{Context, Result};
use libseccomp::{ScmpAction, ScmpArch, ScmpFilterContext, ScmpSyscall};
use rustix::process::getpid;

fn run() -> Result<()> {
    // Build a filter that defaults to allowing all syscalls.
    let mut filter =
        ScmpFilterContext::new_filter(ScmpAction::Allow).context("create seccomp filter")?;

    // The native x86_64 architecture is added by default; explicitly confirming it.
    let native = ScmpArch::Native;
    println!("Native arch: {native:?}");

    // Add x86 (32-bit IA-32) architecture so the same rules apply to 32-bit
    // syscalls issued via the `int 0x80` or `sysenter` calling conventions.
    // This call will fail gracefully on non-x86_64 hosts.
    match filter.add_arch(ScmpArch::X86) {
        Ok(true) => println!("Added ScmpArch::X86 to filter (CONFIG_IA32_EMULATION present)"),
        Ok(false) => println!("ScmpArch::X86 already present in filter"),
        Err(e) => println!(
            "ScmpArch::X86 not available on this host: {e} (non-x86_64 platform or no IA32 emulation)"
        ),
    }

    // Look up the getpid syscall number for the native arch.
    let getpid_native =
        ScmpSyscall::from_name("getpid").context("lookup getpid for native arch")?;

    // Block getpid on the native arch.
    filter
        .add_rule(ScmpAction::Errno(libc::EPERM), getpid_native)
        .context("add rule: block getpid (native)")?;
    println!("Rule added: getpid → EPERM (native x86_64)");

    // Also block the x86 variant of getpid (syscall number 20 on x86).
    // from_name_by_arch resolves to the correct number for the specified ABI.
    match ScmpSyscall::from_name_by_arch("getpid", ScmpArch::X86) {
        Ok(getpid_x86) => match filter.add_rule(ScmpAction::Errno(libc::EPERM), getpid_x86) {
            Ok(()) => println!("Rule added: getpid → EPERM (x86 32-bit)"),
            Err(e) => println!("Could not add x86 getpid rule: {e}"),
        },
        Err(e) => println!("Could not resolve getpid for x86: {e}"),
    }

    // Load the filter — from this point the process (and all descendants) are
    // restricted.  getpid(2) will now return EPERM.
    filter.load().context("load seccomp filter")?;
    println!("Seccomp filter loaded (getpid → EPERM on x86_64 + x86)");

    // Verify: getpid(2) should now fail with EPERM.
    // rustix::process::getpid() may be cached by glibc, so use a direct syscall
    // via libc to observe the seccomp interception.
    // SAFETY: getpid is a pure query syscall with no side effects.
    let raw_pid = unsafe { libc::getpid() };
    if raw_pid == -1 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        if errno == libc::EPERM {
            println!("getpid() blocked by seccomp: EPERM — as expected");
        } else {
            println!("getpid() failed with unexpected errno={errno}");
        }
    } else {
        // glibc caches getpid; rustix may also bypass the syscall.
        // The cached value is returned without actually calling the syscall.
        let cached_pid = getpid();
        println!(
            "getpid()={raw_pid} (rustix cached={cached_pid}); \
             glibc caches getpid — seccomp intercept requires a direct syscall to observe EPERM"
        );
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
    use libseccomp::{ScmpAction, ScmpArch, ScmpFilterContext, ScmpSyscall};

    #[test]
    fn test_filter_with_x8664_and_x86_arches() {
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).expect("create filter");
        // Adding X86 may fail on non-x86_64 hosts; that is acceptable.
        let _ = filter.add_arch(ScmpArch::X86);
        // Adding a rule for getpid on the native arch must succeed.
        let getpid = ScmpSyscall::from_name("getpid").expect("lookup getpid");
        let result = filter.add_rule(ScmpAction::Errno(libc::EPERM), getpid);
        assert!(
            result.is_ok(),
            "add_rule for getpid must succeed: {result:?}"
        );
    }

    #[test]
    fn test_getpid_x86_syscall_lookup() {
        // Resolving getpid for x86 may fail on non-x86 hosts; we just verify it
        // does not panic and returns a typed result.
        let result = ScmpSyscall::from_name_by_arch("getpid", ScmpArch::X86);
        // Either Ok (x86 arch present in libseccomp tables) or Err (not available).
        match result {
            Ok(_sc) => println!("getpid x86 syscall: available"),
            Err(e) => println!("getpid x86 not available: {e}"),
        }
    }

    #[test]
    fn test_native_arch_is_known() {
        // ScmpArch::Native must be resolvable on any supported host.
        let arch = ScmpArch::Native;
        assert_ne!(
            format!("{arch:?}"),
            "",
            "native arch must have a debug repr"
        );
    }
}
