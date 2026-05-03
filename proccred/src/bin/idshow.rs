//! TLPI §9.1 — Show process credentials: UIDs, GIDs, supplementary groups.
use anyhow::Result;

#[allow(clippy::similar_names)] // uid/euid and gid/egid are standard POSIX credential names
fn main() -> Result<()> {
    let uid = rustix::process::getuid();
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
