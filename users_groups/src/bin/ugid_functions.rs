//! TLPI §8.1 — Look up user/group names and IDs via `nix::unistd::User`/`Group`.
//!
//! Demonstrates the two fundamental user/group database lookups:
//! - By name → UID/GID: `getpwnam_r(3)` / `getgrnam_r(3)` (via nix wrappers).
//! - By UID/GID → name: `getpwuid_r(3)` / `getgrgid_r(3)` (not shown here).
//!
//! These functions consult the NSS (Name Service Switch) subsystem, which can
//! read from `/etc/passwd`, `/etc/group`, LDAP, NIS, or other backends
//! configured in `/etc/nsswitch.conf`.
//!
//! UID/GID are stored as `u32` in the kernel and Rust's nix crate represents
//! them as `nix::unistd::Uid`/`Gid` newtypes — stronger typing than raw integers.
//!
//! Key functions: `getpwnam_r(3)`, `getgrnam_r(3)`.
//! Crate: `nix::unistd::User::from_name`, `nix::unistd::Group::from_name`.
//!
//! Usage: `ugid_functions username [groupname]`
use anyhow::Result;
use nix::unistd::{Group, User};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} username [groupname]", args[0]);

    match User::from_name(&args[1]).map_err(|e| anyhow::anyhow!("getpwnam_r: {e}"))? {
        Some(u) => println!("User  '{}' → UID {}", args[1], u.uid),
        None => println!("User  '{}' not found", args[1]),
    }

    if let Some(grp) = args.get(2) {
        match Group::from_name(grp).map_err(|e| anyhow::anyhow!("getgrnam_r: {e}"))? {
            Some(g) => println!("Group '{grp}' → GID {}", g.gid),
            None => println!("Group '{grp}' not found"),
        }
    }
    Ok(())
}
