//! TLPI §39.10 — Raise ambient capabilities and exec a command `[A]`.
//!
//! Ambient capabilities (Linux ≥ 4.3) are a set of capabilities that survive
//! an `execve(2)` of a non-privileged binary (one with no file capabilities
//! and no setuid bit).  They allow a privileged parent to grant specific
//! capabilities to a child that runs as an ordinary binary.
//!
//! This binary attempts to add a specified capability to the Ambient set (which
//! requires the cap to be in both Permitted and Inheritable), then `exec`s the
//! remaining arguments.  The `[A]` tag reflects the need for elevated permissions
//! to have the capability in Permitted before moving it to Ambient.
//!
//! Usage: `cap_launcher <cap_name> <cmd> [args...]`
//! Example: `cap_launcher CAP_NET_BIND_SERVICE /usr/local/bin/myserver`
use std::ffi::CString;

use anyhow::{Context, Result, bail};
use caps::CapSet;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        bail!("Usage: {} <cap_name> <cmd> [args...]", args[0]);
    }
    let cap_name = args[1].to_ascii_uppercase();
    let cap = caps::all()
        .into_iter()
        .find(|c| c.to_string().to_ascii_uppercase() == cap_name)
        .with_context(|| format!("unknown capability: {cap_name}"))?;

    // Raise in Inheritable first (required before raising in Ambient).
    caps::raise(None, CapSet::Inheritable, cap)
        .with_context(|| format!("raise {cap} in Inheritable (need {cap} in Permitted)"))?;
    // Raise in Ambient — this makes the cap survive exec.
    caps::raise(None, CapSet::Ambient, cap)
        .with_context(|| format!("raise {cap} in Ambient (requires kernel ≥ 4.3)"))?;

    println!("Raised {cap} in Ambient; executing {:?}", &args[2..]);

    // Build null-terminated arg list and exec.
    let cmd_cstr = CString::new(args[2].as_str()).context("CString cmd")?;
    let cmd_argv: Vec<CString> = args[2..]
        .iter()
        .map(|s| CString::new(s.as_str()).unwrap())
        .collect();
    let argv_refs: Vec<&CString> = cmd_argv.iter().collect();
    nix::unistd::execvp(&cmd_cstr, &argv_refs).context("execvp")?;
    unreachable!()
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use caps::{CapSet, Capability};

    #[test]
    fn test_ambient_supported_check() {
        // Just check that the ambient_set_supported() query doesn't panic.
        let _ = caps::runtime::ambient_set_supported();
    }

    #[test]
    #[ignore = "requires CAP_NET_BIND_SERVICE in Permitted — run privileged"]
    fn test_raise_ambient_cap_net_bind() {
        assert!(std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok());
        // Would only work if already in Permitted+Inheritable.
        let result = caps::raise(None, CapSet::Ambient, Capability::CAP_NET_BIND_SERVICE);
        // Don't assert success — just verify no panic.
        let _ = result;
    }
}
