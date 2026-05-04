//! TLPI §17 — display POSIX ACL entries for a file (`acl_view`, TLPI §17.4).
//!
//! Linux implements POSIX ACLs as extended attributes on the inode. An ACL has
//! three mandatory base entries (`user::`, `group::`, `other::`) that mirror the
//! traditional Unix mode bits, plus optional named-user and named-group entries,
//! and a `mask::` entry that caps the effective permissions of all non-owner entries.
//! This program calls `acl_get_file(3)` and iterates over every entry, printing
//! the long-text form (matching `getfacl(1)` output) so you can see how the mask
//! and named entries coexist with the base UGO permissions.
//!
//! Usage: `acl_view <file...>`
use anyhow::{Context, Result};
use posix_acl::{ACL_EXECUTE, ACL_READ, ACL_WRITE, PosixACL, Qualifier};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} file...", args[0]);

    for path in &args[1..] {
        // acl_get_file(3): reads the access ACL stored in the "system.posix_acl_access"
        // xattr. On filesystems without xattr support (e.g., vfat) this returns ENOTSUP.
        let acl = PosixACL::read_acl(path).with_context(|| format!("acl_get_file {path}"))?;
        println!("ACL for {path}:");
        for entry in acl.entries() {
            // Qualifier maps 1:1 to the ACL tag types in POSIX (ACL_USER_OBJ,
            // ACL_GROUP_OBJ, ACL_OTHER, ACL_MASK, ACL_USER, ACL_GROUP).
            // Undefined entries are a library artefact for uninitialised slots.
            let qual = match entry.qual {
                Qualifier::UserObj => "user::".to_string(),
                Qualifier::GroupObj => "group::".to_string(),
                Qualifier::Other => "other::".to_string(),
                // The mask entry limits effective permissions for ACL_USER and ACL_GROUP
                // entries; it does NOT affect the owning user or other.
                Qualifier::Mask => "mask::".to_string(),
                Qualifier::User(uid) => format!("user:{uid}:"),
                Qualifier::Group(gid) => format!("group:{gid}:"),
                Qualifier::Undefined => continue,
            };
            // Decode the three permission bits using the POSIX-defined constants.
            let p = entry.perm;
            println!(
                "{qual}{}{}{}",
                if p & ACL_READ != 0 { "r" } else { "-" },
                if p & ACL_WRITE != 0 { "w" } else { "-" },
                if p & ACL_EXECUTE != 0 { "x" } else { "-" },
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
