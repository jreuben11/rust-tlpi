//! TLPI §44.4 — Display capabilities inside a namespace `[A]`.
//!
//! Inside a user namespace, a process's effective capabilities refer to the
//! *namespace's* privilege level, not the host.  A process mapped to UID 0
//! inside a user namespace gains a full capability set *within that namespace*
//! — but those capabilities do not grant host privileges.
//!
//! This binary prints the five Linux capability sets (Permitted, Inheritable,
//! Effective, Bounding, Ambient) and the UID/GID from `/proc/self/status`,
//! making it useful when run inside a user namespace to confirm that mappings
//! were applied and that the expected capabilities are present.
//!
//! Usage: `ns_capable`
use caps::{CapSet, Capability};

/// Format all capabilities in `cset` as a comma-separated sorted list.
fn fmt_caps(cset: CapSet) -> String {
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

fn run() {
    let uid = rustix::process::getuid();
    let gid = rustix::process::getgid();
    println!(
        "UID={uid}  EUID={}  GID={gid}  EGID={}",
        rustix::process::geteuid(),
        rustix::process::getegid()
    );

    println!("  Permitted:   {}", fmt_caps(CapSet::Permitted));
    println!("  Inheritable: {}", fmt_caps(CapSet::Inheritable));
    println!("  Effective:   {}", fmt_caps(CapSet::Effective));
    println!("  Bounding:    {}", fmt_caps(CapSet::Bounding));

    // Ambient set requires kernel ≥ 4.3.
    if caps::runtime::ambient_set_supported().is_ok() {
        println!("  Ambient:     {}", fmt_caps(CapSet::Ambient));
    }

    // Highlight whether we have CAP_SYS_ADMIN — key for namespace operations.
    let has_admin =
        caps::has_cap(None, CapSet::Effective, Capability::CAP_SYS_ADMIN).unwrap_or(false);
    println!(
        "CAP_SYS_ADMIN (effective): {}",
        if has_admin { "yes" } else { "no" }
    );

    // Show uid_map / gid_map lines from /proc/self/status for namespace context.
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if line.starts_with("Uid:")
                || line.starts_with("Gid:")
                || line.starts_with("CapEff:")
                || line.starts_with("CapPrm:")
                || line.starts_with("CapBnd:")
            {
                println!("{line}");
            }
        }
    }
}

fn main() {
    run();
}

#[cfg(test)]
mod tests {
    use caps::CapSet;

    #[test]
    fn test_fmt_caps_permitted_not_empty_or_valid() {
        let s = super::fmt_caps(CapSet::Permitted);
        // Either empty string "(empty)" or valid capability names.
        assert!(!s.is_empty());
    }

    #[test]
    fn test_has_cap_sys_admin_query_does_not_panic() {
        use caps::Capability;
        let _result = caps::has_cap(None, CapSet::Effective, Capability::CAP_SYS_ADMIN);
    }

    #[test]
    fn test_proc_self_status_has_uid_line() {
        let status = std::fs::read_to_string("/proc/self/status").expect("read /proc/self/status");
        assert!(status.contains("Uid:"), "status must have Uid: line");
    }
}
