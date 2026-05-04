//! TLPI §16.2 — `listxattr(2)`: list and display all extended attributes on a file.
//!
//! `listxattr(2)` returns all xattr names for a file as a NUL-separated list
//! of NUL-terminated strings packed into a single buffer.  For each name we
//! then call `getxattr(2)` to retrieve the value.
//!
//! Common xattrs you might see in the wild:
//! - `user.comment` — arbitrary user metadata.
//! - `security.selinux` — `SELinux` security context.
//! - `system.posix_acl_access` — POSIX ACL entries.
//! - `trusted.overlay.opaque` — overlayfs markers.
//!
//! Key syscalls: `listxattr(2)`, `getxattr(2)`.
use anyhow::{Context, Result};
use rustix::fs::{getxattr, listxattr};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} file...", args[0]);

    for path in &args[1..] {
        println!("{path}:");
        let mut list_buf = vec![0u8; 4096];
        let n = listxattr(path, &mut list_buf).with_context(|| format!("listxattr({path})"))?;

        if n == 0 {
            println!("  (no extended attributes)");
            continue;
        }

        // The kernel returns the names as: "name1\0name2\0name3\0" — split on NUL bytes.
        for name_bytes in list_buf[..n].split(|&b| b == 0).filter(|s| !s.is_empty()) {
            let name = std::str::from_utf8(name_bytes).unwrap_or("(invalid)");
            let mut val_buf = vec![0u8; 256];
            match getxattr(path, name, &mut val_buf) {
                Ok(vn) => {
                    let val = std::str::from_utf8(&val_buf[..vn]).unwrap_or("(binary)");
                    println!("  {name}={val:?}");
                }
                Err(e) => println!("  {name}=(error: {e})"),
            }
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
