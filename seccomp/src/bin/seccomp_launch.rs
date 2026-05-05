//! TLPI §63.5 — Apply a seccomp filter and exec a child command `[A]`.
//!
//! Demonstrates the common pattern of installing a seccomp whitelist in a
//! launcher process before exec'ing an untrusted child.  The filter is loaded
//! after `fork(2)` in the child so the parent remains unrestricted.
//!
//! The child is restricted to a minimal syscall set: read, write, exit,
//! `exit_group`, brk, mmap, munmap, fstat, close — enough for simple I/O.
//! Any other syscall kills the process with `SECCOMP_RET_KILL_PROCESS`.
//!
//! Usage: `seccomp_launch <cmd> [args...]`
use std::ffi::CString;

use anyhow::{Context, Result, bail};
use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

/// Install a minimal whitelist before exec'ing the child.
fn install_filter() -> Result<()> {
    // Default action: kill the whole process on any unlisted syscall.
    let mut filter =
        ScmpFilterContext::new_filter(ScmpAction::KillProcess).context("create filter")?;

    // Allow only the minimal set needed for a trivial program.
    let allowed = [
        "read",
        "write",
        "exit",
        "exit_group",
        "brk",
        "mmap",
        "mmap2",
        "munmap",
        "fstat",
        "fstat64",
        "close",
        "execve",
    ];
    for name in allowed {
        if let Ok(sc) = ScmpSyscall::from_name(name) {
            filter
                .add_rule(ScmpAction::Allow, sc)
                .with_context(|| format!("add allow {name}"))?;
        }
    }

    filter.load().context("load filter")
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!("Usage: {} <cmd> [args...]", args[0]);
    }

    // SAFETY: fork() is safe in a single-threaded context; no mutexes held.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => {
            // Parent: wait for child and report exit status.
            let status = nix::sys::wait::waitpid(child, None).context("waitpid")?;
            println!("child exited: {status:?}");
        }
        nix::unistd::ForkResult::Child => {
            install_filter().expect("install seccomp filter");

            let cmd = CString::new(args[1].as_str()).unwrap();
            let cmd_args: Vec<CString> = args[1..]
                .iter()
                .map(|s| CString::new(s.as_str()).unwrap())
                .collect();
            let argv_refs: Vec<&CString> = cmd_args.iter().collect();
            let _ = nix::unistd::execvp(&cmd, &argv_refs);
            unreachable!("execvp returned");
        }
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
    fn test_kill_process_default() {
        let filter = ScmpFilterContext::new_filter(ScmpAction::KillProcess);
        assert!(filter.is_ok());
    }

    #[test]
    fn test_allow_read_write() {
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::KillProcess).unwrap();
        for name in &["read", "write", "exit_group"] {
            let sc = ScmpSyscall::from_name(name).unwrap();
            filter.add_rule(ScmpAction::Allow, sc).unwrap();
        }
    }
}
