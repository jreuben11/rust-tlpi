//! TLPI §8.1 — Look up user/group names and IDs via `nix::unistd::User`/`Group`.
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
