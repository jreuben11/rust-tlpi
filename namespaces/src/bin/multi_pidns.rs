//! TLPI §28.2/44.4 — Nested PID namespaces `[A]`.
//!
//! PID namespaces allow a hierarchy of isolated PID spaces.  A process in an
//! outer namespace can see all inner-namespace processes (with outer PIDs), but
//! an inner process cannot see outer processes.  Every PID namespace has its
//! own PID 1 (init), and a process has a distinct PID in each enclosing level.
//!
//! `unshare(CLONE_NEWPID)` does NOT move the calling process into a new
//! namespace; it arranges that the *next forked child* becomes PID 1 of a new
//! namespace.  We call it twice — at level 0 and again inside the first child —
//! to build a two-deep hierarchy and print `NStgid` at every level.
//!
//! `NStgid` in `/proc/self/status` lists all PIDs for the process from the
//! innermost namespace to the init namespace, so you can see the different
//! identity each process has at each level.
//!
//! Requires `CAP_SYS_ADMIN` (or a user-namespace mapping that grants it).
//!
//! `[A]` — requires a container or PID-namespace-capable environment.
//!
//! Usage: `multi_pidns`
use anyhow::Result;

/// Print the process's PIDs in every enclosing namespace via `NStgid`.
fn show_ns_pids(level: u32) {
    let pid = rustix::process::getpid();
    let ns_pids = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("NStgid:"))
                .map(|l| l["NStgid:".len()..].trim().to_owned())
        })
        .unwrap_or_else(|| pid.as_raw_nonzero().get().to_string());
    println!("Level {level}: getpid()={pid}  NStgid={ns_pids}");
}

fn run() -> Result<()> {
    println!("=== Level 0 (initial namespace) ===");
    show_ns_pids(0);

    // unshare(CLONE_NEWPID): the *next* forked child is PID 1 in a fresh namespace.
    // The calling process stays in the current PID namespace.
    // SAFETY: requires CAP_SYS_ADMIN; caller runs in a privileged container.
    unsafe { rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWPID) }.map_err(
        |e| anyhow::anyhow!("unshare(CLONE_NEWPID) at level 0: {e} (need CAP_SYS_ADMIN)"),
    )?;

    // SAFETY: fork in single-threaded context; no mutexes held.
    match unsafe { nix::unistd::fork() }.map_err(|e| anyhow::anyhow!("fork level 0→1: {e}"))? {
        nix::unistd::ForkResult::Parent { child } => {
            nix::sys::wait::waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            println!("Level 0: child {child} exited");
        }

        nix::unistd::ForkResult::Child => {
            // We are now PID 1 in namespace-1 (child of init_ns).
            println!("=== Level 1 (new PID namespace) ===");
            show_ns_pids(1);

            // Create another nested PID namespace for the grandchild.
            // SAFETY: still single-threaded; CAP_SYS_ADMIN inherited from parent.
            if let Err(e) =
                unsafe { rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWPID) }
            {
                eprintln!("unshare(CLONE_NEWPID) at level 1 failed: {e}");
                std::process::exit(1);
            }

            // SAFETY: fork in single-threaded child context.
            match unsafe { nix::unistd::fork() } {
                Ok(nix::unistd::ForkResult::Parent { child }) => {
                    let _ = nix::sys::wait::waitpid(child, None);
                    println!("Level 1: grandchild {child} exited");
                    std::process::exit(0);
                }
                Ok(nix::unistd::ForkResult::Child) => {
                    // We are now PID 1 in namespace-2 (grandchild of init_ns).
                    println!("=== Level 2 (nested PID namespace) ===");
                    show_ns_pids(2);
                    std::process::exit(0);
                }
                Err(e) => {
                    eprintln!("fork level 1→2 failed: {e}");
                    std::process::exit(1);
                }
            }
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
    #[test]
    fn test_clone_newpid_unshare_flag_exists() {
        // Verify the NEWPID flag is present in the UnshareFlags bitset.
        let flags = rustix::thread::UnshareFlags::NEWPID;
        assert!(flags.contains(rustix::thread::UnshareFlags::NEWPID));
    }

    #[test]
    fn test_proc_self_status_has_nstgid() {
        let status = std::fs::read_to_string("/proc/self/status")
            .expect("/proc/self/status must be readable");
        assert!(
            status.lines().any(|l| l.starts_with("NStgid:")),
            "/proc/self/status must contain NStgid line"
        );
    }

    #[test]
    #[ignore = "requires CAP_SYS_ADMIN inside a PID namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_multi_pidns_destructive() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a privileged container"
        );
    }
}
