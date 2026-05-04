//! TLPI §9.1 — Display process credentials: real/effective UIDs, GIDs, supplementary groups.
//!
//! Every Linux process carries a set of numeric credentials used for access
//! control. The *real* UID/GID identifies who owns the process. The *effective*
//! UID/GID is what the kernel checks for most permission decisions (file access,
//! signal sending). They differ when a set-UID binary runs: the effective UID
//! becomes the file owner's UID while the real UID remains the caller's. A
//! process also has a list of supplementary GIDs (from `/etc/group`) that are
//! checked in addition to the effective GID for group access.
//!
//! Key syscalls: `getuid(2)`, `geteuid(2)`, `getgid(2)`, `getegid(2)`, `getgroups(2)`.
//!
//! Usage: `idshow`
use anyhow::Result;

#[allow(clippy::similar_names)] // uid/euid and gid/egid are standard POSIX credential names
fn main() -> Result<()> {
    // `getuid(2)` / `getgid(2)` return the real credentials (set at login).
    let uid = rustix::process::getuid();
    // `geteuid(2)` / `getegid(2)` return the effective credentials (used for
    // access checks); differ from real UID/GID when a set-UID binary is running.
    let euid = rustix::process::geteuid();
    let gid = rustix::process::getgid();
    let egid = rustix::process::getegid();

    println!("UID={uid}  EUID={euid}");
    println!("GID={gid}  EGID={egid}");

    let groups = nix::unistd::getgroups().map_err(|e| anyhow::anyhow!("getgroups: {e}"))?;
    let gids: Vec<String> = groups.iter().map(|g| g.as_raw().to_string()).collect();
    println!("Supplementary GIDs: {}", gids.join(", "));

    Ok(())
}
