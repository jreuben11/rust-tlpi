//! TLPI §8.1 — Look up user/group names and IDs via `getpwnam`/`getgrnam`.
//!
//! Usage: `ugid_functions username [groupname]`
use anyhow::{Context, Result};
use std::ffi::CString;

fn uid_from_name(name: &str) -> Result<Option<libc::uid_t>> {
    let cname = CString::new(name).context("invalid username")?;
    // SAFETY: getpwnam is safe; result is valid until next getpwnam call.
    let pw = unsafe { libc::getpwnam(cname.as_ptr()) };
    if pw.is_null() { Ok(None) } else { Ok(Some(unsafe { (*pw).pw_uid })) }
}

fn gid_from_name(name: &str) -> Result<Option<libc::gid_t>> {
    let cname = CString::new(name).context("invalid groupname")?;
    // SAFETY: getgrnam is safe; result is valid until next getgrnam call.
    let gr = unsafe { libc::getgrnam(cname.as_ptr()) };
    if gr.is_null() { Ok(None) } else { Ok(Some(unsafe { (*gr).gr_gid })) }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} username [groupname]", args[0]);

    match uid_from_name(&args[1])? {
        Some(uid) => println!("User  '{}' → UID {uid}", args[1]),
        None => println!("User  '{}' not found", args[1]),
    }

    if let Some(grp) = args.get(2) {
        match gid_from_name(grp)? {
            Some(gid) => println!("Group '{grp}' → GID {gid}"),
            None => println!("Group '{grp}' not found"),
        }
    }
    Ok(())
}
