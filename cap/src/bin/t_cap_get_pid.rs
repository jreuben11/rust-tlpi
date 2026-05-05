//! TLPI §39.3 — Display capabilities of a target process by PID `[C]`.
//!
//! Reads the Permitted, Inheritable, and Effective capability sets for a
//! given PID using `capget(2)` (via the `caps` crate).  The bounding and
//! ambient sets are per-process and readable only for the calling process
//! (or with `CAP_SYS_PTRACE`).
//!
//! `caps::read(Some(pid), CapSet::*)` uses `/proc/<pid>/status` on Linux to
//! read capability information for another process.
//!
//! Usage: `t_cap_get_pid <pid>`
use anyhow::{Context, Result, bail};
use caps::CapSet;

fn print_caps(pid: i32, cset: CapSet, label: &str) {
    match caps::read(Some(pid), cset) {
        Ok(set) => {
            let mut names: Vec<String> = set.iter().map(std::string::ToString::to_string).collect();
            names.sort();
            println!(
                "  {label}: {}",
                if names.is_empty() {
                    "(empty)".to_string()
                } else {
                    names.join(", ")
                }
            );
        }
        Err(e) => println!("  {label}: (error: {e})"),
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <pid>", args[0]);
    }
    let pid: i32 = args[1].parse().context("parse PID")?;

    println!("Capabilities of PID {pid}:");
    print_caps(pid, CapSet::Permitted, "Permitted");
    print_caps(pid, CapSet::Inheritable, "Inheritable");
    print_caps(pid, CapSet::Effective, "Effective");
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
    use caps::CapSet;

    #[test]
    fn test_get_self_caps_by_pid() {
        let pid = std::process::id().cast_signed();
        // Reading our own caps by PID should succeed.
        let result = caps::read(Some(pid), CapSet::Permitted);
        assert!(result.is_ok(), "read self caps by pid: {result:?}");
    }

    #[test]
    fn test_get_caps_bad_pid_errors() {
        // PID 0 is special — it means "self" in the caps crate.
        // Use an implausibly large PID that doesn't exist.
        let result = caps::read(Some(i32::MAX), CapSet::Permitted);
        // Should fail with an error (ESRCH / EINVAL / etc.)
        assert!(result.is_err(), "expected error for nonexistent PID");
    }
}
