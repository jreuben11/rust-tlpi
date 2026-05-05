//! TLPI §44.4 — Display process credentials inside a namespace.
//!
//! Shows UID, GID, supplementary groups, and the `/proc/self/status` lines
//! that reveal the UID/GID mapping from namespace to host.  Useful for
//! verifying that `CLONE_NEWUSER` mappings were applied correctly.
//!
//! Usage: `show_creds`

fn run() {
    println!(
        "UID={}  EUID={}  GID={}  EGID={}",
        rustix::process::getuid(),
        rustix::process::geteuid(),
        rustix::process::getgid(),
        rustix::process::getegid(),
    );

    // Read supplementary groups.
    let groups = nix::unistd::getgroups().unwrap_or_default();
    if groups.is_empty() {
        println!("Groups: (none)");
    } else {
        let gids: Vec<String> = groups.iter().map(|g| g.as_raw().to_string()).collect();
        println!("Groups: {}", gids.join(", "));
    }

    // Show ns-relevant lines from /proc/self/status.
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if line.starts_with("Uid:")
                || line.starts_with("Gid:")
                || line.starts_with("Groups:")
                || line.starts_with("CapEff:")
                || line.starts_with("CapPrm:")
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
    #[test]
    fn test_show_creds_runs() {
        let uid = rustix::process::getuid();
        let gid = rustix::process::getgid();
        assert!(uid.as_raw() < u32::MAX);
        assert!(gid.as_raw() < u32::MAX);
    }

    #[test]
    fn test_proc_self_status_readable() {
        let status = std::fs::read_to_string("/proc/self/status");
        assert!(status.is_ok(), "should be able to read /proc/self/status");
        assert!(status.unwrap().contains("Uid:"));
    }
}
