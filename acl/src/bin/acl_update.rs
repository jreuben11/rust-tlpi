//! TLPI §17 — modify POSIX ACL entries on a file (`acl_update`, TLPI §17.5).
//!
//! POSIX ACLs extend the traditional Unix permission model with per-user and
//! per-group entries. This program demonstrates `acl_get_file(3)` + `acl_set_file(3)`:
//! read an existing ACL, insert or overwrite a named-user entry, then write it back.
//! The `posix-acl` crate wraps the underlying `libacl` calls and automatically
//! recalculates the ACL mask entry, which bounds the effective permissions of
//! all named-user and named-group entries.
//!
//! Usage: `acl_update <file> <uid> <perms>` where perms is an octal digit (0-7)
use anyhow::{Context, Result};
use posix_acl::{PosixACL, Qualifier};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 4, "Usage: {} file uid perms(octal)", args[0]);
    let path = &args[1];
    let uid: u32 = args[2].parse().context("uid must be a number")?;
    // Perms are provided as an octal digit (0-7) matching rwx bit positions.
    let perm: u32 = u32::from_str_radix(&args[3], 8).context("perms must be octal (0-7)")?;

    // acl_get_file(3): reads the access ACL from the file's extended attribute
    // (stored as "system.posix_acl_access" xattr on Linux). Returns ENODATA if
    // the file has only the minimal base ACL implied by mode bits.
    let mut acl = PosixACL::read_acl(path).with_context(|| format!("acl_get_file {path}"))?;

    // acl_set_entry / acl_create_entry: upserts the ACL_USER entry for this UID.
    // After this call the ACL may violate the invariant that the mask must be >= any
    // named-user perm; the library recalculates the mask on write_acl.
    acl.set(Qualifier::User(uid), perm);

    // acl_set_file(3): serialises the in-memory ACL and writes it back as the
    // "system.posix_acl_access" xattr. Requires the calling process to own the file
    // or hold CAP_FOWNER; fails with EINVAL if the ACL is malformed.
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
