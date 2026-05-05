//! TLPI §28.4/44.5 — Credential switching within a namespace then exec `[A]`.
//!
//! Demonstrates dropping privileges by switching UID/GID with `setresuid(2)` /
//! `setresgid(2)` before executing a command.  Both real, effective, and saved
//! set-user-ID are updated to the target to prevent privilege re-escalation.
//!
//! The optional `-v` flag prints effective UID, GID, and capability sets
//! (via `/proc/self/status`) before the exec, useful when running inside a
//! user namespace where the outer-ns root maps to an inner-ns UID.
//!
//! `[A]` — requires `CAP_SETUID`/`CAP_SETGID` or a user-namespace root mapping.
//!
//! Usage: `cred_launcher [-u UID] [-g GID] [-v] -- <cmd> [args...]`
use std::ffi::CString;

use anyhow::{Context, Result, bail};
use nix::unistd::{Gid, Uid};

#[allow(clippy::similar_names)] // uid/gid/euid/egid are inherently alike — no better names
fn print_creds() {
    let uid = nix::unistd::getuid();
    let gid = nix::unistd::getgid();
    let euid = nix::unistd::geteuid();
    let egid = nix::unistd::getegid();
    println!("  uid={uid} gid={gid} euid={euid} egid={egid}");

    // Print capability bounding and effective sets from /proc/self/status.
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if line.starts_with("Cap") {
                println!("  {line}");
            }
        }
    }
}

#[allow(clippy::similar_names)] // uid/gid option vars are inherently alike — no better names
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!(
            "Usage: {} [-u UID] [-g GID] [-v] -- <cmd> [args...]",
            args[0]
        );
    }

    let mut new_uid: Option<u32> = None;
    let mut new_gid: Option<u32> = None;
    let mut verbose = false;
    let mut cmd_start = args.len();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-u" => {
                i += 1;
                new_uid = Some(
                    args.get(i)
                        .context("missing UID after -u")?
                        .parse::<u32>()
                        .context("invalid UID")?,
                );
            }
            "-g" => {
                i += 1;
                new_gid = Some(
                    args.get(i)
                        .context("missing GID after -g")?
                        .parse::<u32>()
                        .context("invalid GID")?,
                );
            }
            "-v" => {
                verbose = true;
            }
            "--" => {
                cmd_start = i + 1;
                break;
            }
            other if other.starts_with('-') => {
                bail!("unknown flag: {other}");
            }
            _ => {
                cmd_start = i;
                break;
            }
        }
        i += 1;
    }

    if cmd_start >= args.len() {
        bail!(
            "Usage: {} [-u UID] [-g GID] [-v] -- <cmd> [args...]",
            args[0]
        );
    }

    if verbose {
        println!("Before credential switch:");
        print_creds();
    }

    // Drop group first — must happen before dropping UID, or we lose the
    // privilege needed to call setresgid.
    if let Some(gid) = new_gid {
        let g = Gid::from_raw(gid);
        nix::unistd::setresgid(g, g, g).context("setresgid")?;
    }

    // Drop user identity — sets real, effective, and saved UIDs atomically.
    if let Some(uid) = new_uid {
        let u = Uid::from_raw(uid);
        nix::unistd::setresuid(u, u, u).context("setresuid")?;
    }

    if verbose {
        println!("After credential switch:");
        print_creds();
        println!("Executing: {:?}", &args[cmd_start..]);
    }

    let cmd = CString::new(args[cmd_start].as_str()).context("CString cmd")?;
    let cmd_argv: Vec<CString> = args[cmd_start..]
        .iter()
        .map(|s| CString::new(s.as_str()).expect("NUL in arg"))
        .collect();
    let argv_refs: Vec<&CString> = cmd_argv.iter().collect();
    nix::unistd::execvp(&cmd, &argv_refs).context("execvp")?;
    unreachable!()
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use nix::unistd::{Gid, Uid};

    #[test]
    fn test_current_uid_gid_are_valid() {
        let uid = nix::unistd::getuid();
        let gid = nix::unistd::getgid();
        // UIDs/GIDs in a running process are always valid (not u32::MAX).
        assert_ne!(uid, Uid::from_raw(u32::MAX));
        assert_ne!(gid, Gid::from_raw(u32::MAX));
    }

    #[test]
    fn test_proc_self_status_has_cap_fields() {
        let status =
            std::fs::read_to_string("/proc/self/status").expect("/proc/self/status readable");
        assert!(
            status.lines().any(|l| l.starts_with("Cap")),
            "expected Cap* lines in /proc/self/status"
        );
    }

    #[test]
    #[ignore = "requires CAP_SETUID/CAP_SETGID or user-namespace root; set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_cred_launcher_destructive() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a privileged container"
        );
    }
}
