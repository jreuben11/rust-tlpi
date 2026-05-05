//! TLPI §44.2 — Get or set the system hostname via `gethostname(2)`/`sethostname(2)`.
//!
//! `sethostname(2)` changes the hostname visible to `uname -n` and to any process
//! in the same UTS namespace.  Inside a `CLONE_NEWUTS` namespace the change is
//! isolated: the host system's hostname is unaffected.
//!
//! Requires `CAP_SYS_ADMIN` (or `CAP_SYS_HOSTNAME` on kernels ≥ 5.2) to set
//! the hostname; reading it is unprivileged.
//!
//! Usage: `hostname`                  — print current hostname
//!        `hostname <new-hostname>`   — set hostname and print confirmation
use anyhow::{Context, Result};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    match args.len() {
        1 => {
            // Read-only: print the current hostname.
            let name = rustix::system::uname()
                .nodename()
                .to_string_lossy()
                .into_owned();
            println!("{name}");
        }
        2 => {
            // Set hostname to the supplied argument.
            // sethostname(2) requires CAP_SYS_ADMIN inside the UTS namespace.
            nix::unistd::sethostname(&args[1]).context("sethostname")?;
            let name = rustix::system::uname()
                .nodename()
                .to_string_lossy()
                .into_owned();
            println!("hostname set to: {name}");
        }
        _ => {
            anyhow::bail!("Usage: {} [<new-hostname>]", args[0]);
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
    fn test_current_hostname_not_empty() {
        let name = rustix::system::uname()
            .nodename()
            .to_string_lossy()
            .into_owned();
        assert!(!name.is_empty(), "hostname should not be empty");
    }

    #[test]
    fn test_sethostname_requires_privilege() {
        // On a non-root test runner, sethostname should fail with EPERM.
        let uid = rustix::process::getuid();
        if uid.as_raw() != 0 {
            let result = nix::unistd::sethostname("tlpi-test");
            assert!(
                result.is_err(),
                "sethostname must fail without CAP_SYS_ADMIN"
            );
        }
    }
}
