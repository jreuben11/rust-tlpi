//! TLPI §17 — modify POSIX ACL entries on a file (`acl_update`, TLPI §17.5).
//!
//! Reads current ACL, adds/updates a named-user entry, recalculates the mask,
//! then writes the ACL back.
//!
//! Usage: `acl_update <file> <uid> <perms>` where perms is an octal digit (0-7)
use anyhow::{Context, Result};
use posix_acl::{PosixACL, Qualifier};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 4, "Usage: {} file uid perms(octal)", args[0]);
    let path = &args[1];
    let uid: u32 = args[2].parse().context("uid must be a number")?;
    let perm: u32 = u32::from_str_radix(&args[3], 8).context("perms must be octal (0-7)")?;

    let mut acl = PosixACL::read_acl(path).with_context(|| format!("acl_get_file {path}"))?;
    acl.set(Qualifier::User(uid), perm);
    acl.write_acl(path)
        .with_context(|| format!("acl_set_file {path}"))?;
    println!("Updated ACL for {path}: user:{uid}={perm:03o}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
