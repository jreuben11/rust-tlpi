//! TLPI §44.2 — `CLONE_NEWUTS` hostname isolation `[A]`.
//!
//! A UTS namespace (Unix Time-sharing System) provides per-namespace hostname
//! and NIS domain name.  Creating one with `clone(2)` or `unshare(2)` using
//! `CLONE_NEWUTS` gives the new namespace an independent hostname that can be
//! changed without affecting the parent namespace.
//!
//! This binary forks a child into a new UTS namespace, changes the hostname
//! inside it, and demonstrates that the parent's hostname is unaffected.
//!
//! Usage: `demo_uts_namespaces`
use anyhow::{Context, Result};

fn run() -> Result<()> {
    // rustix::system::uname() returns Uname directly (not a Result).
    let parent_name = rustix::system::uname()
        .nodename()
        .to_string_lossy()
        .into_owned();
    println!("Parent hostname: {parent_name}");

    // SAFETY: fork in single-threaded context; no mutex held.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => {
            nix::sys::wait::waitpid(child, None).context("waitpid")?;
            let after = rustix::system::uname()
                .nodename()
                .to_string_lossy()
                .into_owned();
            println!("Parent hostname after child exit: {after}");
        }
        nix::unistd::ForkResult::Child => {
            // Enter a new UTS namespace — hostname changes are now isolated.
            // SAFETY: CLONE_NEWUTS requires CAP_SYS_ADMIN; caller provides it.
            let ret = unsafe { libc::unshare(libc::CLONE_NEWUTS) };
            if ret != 0 {
                eprintln!(
                    "unshare(CLONE_NEWUTS) failed: {}  (need CAP_SYS_ADMIN)",
                    std::io::Error::last_os_error()
                );
                std::process::exit(1);
            }

            nix::unistd::sethostname("tlpi-uts-demo").context("sethostname")?;
            let child_name = rustix::system::uname()
                .nodename()
                .to_string_lossy()
                .into_owned();
            println!("Child hostname (new UTS ns): {child_name}");
            std::process::exit(0);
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
    fn test_uname_returns_hostname() {
        let name = rustix::system::uname()
            .nodename()
            .to_string_lossy()
            .into_owned();
        assert!(!name.is_empty(), "nodename should not be empty");
    }
}
