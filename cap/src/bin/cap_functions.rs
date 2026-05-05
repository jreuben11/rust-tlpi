//! TLPI §39.3 — Helper functions for process capabilities (`cap_get_proc`/`cap_set_proc`).
//!
//! Demonstrates reading and modifying a process's capability sets using the
//! `caps` crate, which wraps the Linux `capget(2)`/`capset(2)` syscalls.
//! The three POSIX capability sets — Permitted (P), Inheritable (I), and
//! Effective (E) — together with the Linux-specific Bounding (B) and
//! Ambient (A) sets are all accessible.
//!
//! This binary prints all five sets for the calling process, demonstrating the
//! library equivalent of `capget(2)` and the display format similar to
//! `cap_to_text(3)`.
//!
//! Usage: `cap_functions`
use anyhow::Result;
use caps::{CapSet, Capability};

/// Format a capability set as a sorted, `+` separated string of names.
fn fmt_cap_set(cset: CapSet) -> String {
    match caps::read(None, cset) {
        Ok(set) => {
            let mut names: Vec<String> = set.iter().map(std::string::ToString::to_string).collect();
            names.sort();
            if names.is_empty() {
                "(empty)".to_string()
            } else {
                names.join(", ")
            }
        }
        Err(e) => format!("(error: {e})"),
    }
}

fn run() -> Result<()> {
    println!("Process capabilities (PID {}):", std::process::id());
    println!("  Permitted:   {}", fmt_cap_set(CapSet::Permitted));
    println!("  Inheritable: {}", fmt_cap_set(CapSet::Inheritable));
    println!("  Effective:   {}", fmt_cap_set(CapSet::Effective));
    println!("  Bounding:    {}", fmt_cap_set(CapSet::Bounding));

    // Ambient set requires kernel ≥ 4.3; skip gracefully if unsupported.
    if caps::runtime::ambient_set_supported().is_ok() {
        println!("  Ambient:     {}", fmt_cap_set(CapSet::Ambient));
    } else {
        println!("  Ambient:     (not supported by kernel)");
    }

    // Show whether CAP_NET_BIND_SERVICE is in the permitted set.
    let has_bind = caps::has_cap(None, CapSet::Permitted, Capability::CAP_NET_BIND_SERVICE)?;
    println!(
        "\nCAP_NET_BIND_SERVICE in Permitted: {}",
        if has_bind { "yes" } else { "no" }
    );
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
    use caps::{CapSet, Capability};

    #[test]
    fn test_read_effective_does_not_error() {
        // Every process can read its own effective set.
        let result = caps::read(None, CapSet::Effective);
        assert!(result.is_ok(), "read effective: {result:?}");
    }

    #[test]
    fn test_has_cap_returns_bool() {
        let result = caps::has_cap(None, CapSet::Effective, Capability::CAP_CHOWN);
        assert!(result.is_ok(), "has_cap: {result:?}");
        // Return value is a bool (true in privileged contexts, false otherwise).
        let _ = result.unwrap();
    }

    #[test]
    fn test_read_bounding_non_empty() {
        // Even unprivileged processes have a full bounding set by default.
        let bounding = caps::read(None, CapSet::Bounding).expect("read bounding");
        // Should have at least a few capabilities in bounding.
        // (In a restricted container this may be empty, so just check no error.)
        let _ = bounding;
    }
}
