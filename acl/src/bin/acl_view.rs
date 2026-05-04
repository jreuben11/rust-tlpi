//! TLPI §17 — display POSIX ACL entries for a file (`acl_view`, TLPI §17.4).
//!
//! Usage: `acl_view <file...>`
use anyhow::{Context, Result};
use posix_acl::{ACL_EXECUTE, ACL_READ, ACL_WRITE, PosixACL, Qualifier};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} file...", args[0]);

    for path in &args[1..] {
        let acl = PosixACL::read_acl(path).with_context(|| format!("acl_get_file {path}"))?;
        println!("ACL for {path}:");
        for entry in acl.entries() {
            let qual = match entry.qual {
                Qualifier::UserObj => "user::".to_string(),
                Qualifier::GroupObj => "group::".to_string(),
                Qualifier::Other => "other::".to_string(),
                Qualifier::Mask => "mask::".to_string(),
                Qualifier::User(uid) => format!("user:{uid}:"),
                Qualifier::Group(gid) => format!("group:{gid}:"),
                Qualifier::Undefined => continue,
            };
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
