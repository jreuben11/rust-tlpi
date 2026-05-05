//! TLPI §28.2 — `clone(2)` with namespace-isolation flags `[A]`.
//!
//! Unlike `demo_clone.rs` (which shows resource-sharing flags like `CLONE_VM`),
//! this program demonstrates namespace-creating flags: `CLONE_NEWUTS`,
//! `CLONE_NEWPID`, `CLONE_NEWIPC`, `CLONE_NEWNET`.  Each flag places the child
//! in a fresh, isolated instance of the corresponding namespace — changes made
//! inside (e.g. a new hostname via `sethostname(2)`) are invisible to the parent.
//!
//! `CLONE_NEWPID` is particularly striking: the child's PID inside the new
//! namespace is always 1, even though `getpid()` in the parent returns the real
//! kernel PID.  The child must not fork further descendants without an init
//! handler, because if PID 1 exits all remaining processes in the namespace are
//! SIGKILL'd.
//!
//! All namespace-creating flags require `CAP_SYS_ADMIN` (or equivalent user-ns
//! privilege).  The binary is therefore `[A]`-tagged and requires running with
//! `TLPI_ALLOW_DESTRUCTIVE=1` set in the environment, or inside a privileged
//! container.
//!
//! Usage: `t_clone [flags]`
//!   flags: `u`=`CLONE_NEWUTS`  `p`=`CLONE_NEWPID`  `i`=`CLONE_NEWIPC`  `n`=`CLONE_NEWNET`
use nix::sched::{CloneFlags, clone as nix_clone};
use nix::sys::wait::waitpid;
use nix::unistd::getpid;

const STACK_SIZE: usize = 65_536;

/// Parse a flag string into a `CloneFlags` bitmask.
/// Unknown characters are silently ignored — same convention as `demo_clone`.
fn parse_flags(s: &str) -> CloneFlags {
    let mut flags = CloneFlags::empty();
    for c in s.chars() {
        match c {
            'u' => flags |= CloneFlags::CLONE_NEWUTS,
            'p' => flags |= CloneFlags::CLONE_NEWPID,
            'i' => flags |= CloneFlags::CLONE_NEWIPC,
            'n' => flags |= CloneFlags::CLONE_NEWNET,
            _ => {}
        }
    }
    flags
}

fn run() -> anyhow::Result<()> {
    // [A]-tag guard: namespace creation requires CAP_SYS_ADMIN / privileged env.
    if std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_err() {
        eprintln!(
            "t_clone: set TLPI_ALLOW_DESTRUCTIVE=1 to run (requires CAP_SYS_ADMIN \
             or unprivileged user namespaces; run inside a privileged container)"
        );
        std::process::exit(0);
    }

    let flags_arg = std::env::args().nth(1).unwrap_or_default();
    let flags = parse_flags(&flags_arg);

    println!("Parent: PID={} flags={flags:?}", getpid());

    let mut stack = vec![0u8; STACK_SIZE];
    let want_uts = flags.contains(CloneFlags::CLONE_NEWUTS);

    // SAFETY: the callback only calls async-signal-safe or safe operations
    // (println, sethostname, libc getpid, _exit).  The parent calls waitpid()
    // immediately after clone(), so the callback lifetime is covered.
    let child_pid = unsafe {
        nix_clone(
            Box::new(move || {
                // Inside CLONE_NEWPID the child appears as PID 1 in its own namespace.
                // libc::getpid() reads the kernel-visible (namespace) PID.
                let ns_pid = libc::getpid();
                println!("Child:  namespace-PID={ns_pid}");

                if want_uts {
                    // Demonstrate UTS isolation: change hostname; parent is unaffected.
                    let name = std::ffi::CString::new("tlpi-clone-demo").expect("CString");
                    // SAFETY: name is a valid NUL-terminated hostname string.
                    let ret = libc::sethostname(name.as_ptr(), name.as_bytes().len());
                    if ret != 0 {
                        eprintln!(
                            "sethostname: {}  (need CAP_SYS_ADMIN or CLONE_NEWUSER)",
                            std::io::Error::last_os_error()
                        );
                    } else {
                        println!(
                            "Child:  hostname set to 'tlpi-clone-demo' (isolated in NEWUTS ns)"
                        );
                    }
                }

                // Flush before nix's clone shim calls _exit(), which skips stdio flush.
                let _ = std::io::Write::flush(&mut std::io::stdout());
                0
            }),
            &mut stack,
            flags,
            // Send SIGCHLD to parent on child exit so waitpid() can reap normally.
            Some(libc::SIGCHLD),
        )
    };

    let child_pid = child_pid.map_err(|e| anyhow::anyhow!("clone: {e}"))?;
    waitpid(child_pid, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;

    println!("Parent: child reaped");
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
    use nix::sched::CloneFlags;

    use super::*;

    #[test]
    fn test_parse_flags_empty_string_gives_empty() {
        assert_eq!(parse_flags(""), CloneFlags::empty());
    }

    #[test]
    fn test_parse_flags_all_namespace_chars() {
        let flags = parse_flags("upin");
        assert!(flags.contains(CloneFlags::CLONE_NEWUTS));
        assert!(flags.contains(CloneFlags::CLONE_NEWPID));
        assert!(flags.contains(CloneFlags::CLONE_NEWIPC));
        assert!(flags.contains(CloneFlags::CLONE_NEWNET));
    }

    #[test]
    fn test_parse_flags_unknown_chars_ignored() {
        // Characters not in [upin] must be silently dropped.
        let flags = parse_flags("uXqZ");
        assert!(flags.contains(CloneFlags::CLONE_NEWUTS));
        assert!(!flags.contains(CloneFlags::CLONE_NEWPID));
        assert!(!flags.contains(CloneFlags::CLONE_NEWIPC));
        assert!(!flags.contains(CloneFlags::CLONE_NEWNET));
    }
}
