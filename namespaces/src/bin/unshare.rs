//! TLPI §44.7 — `unshare(2)` — disassociate from namespaces `[A]`.
//!
//! `unshare(2)` moves the calling process into new namespaces without forking.
//! It is the basis for the `unshare(1)` utility.  Unlike `clone(2)`, it does
//! not create a new process — the calling process itself becomes the sole
//! member of the new namespace(s).
//!
//! This binary accepts the same `--uts/--ipc/...` flags as `ns_child_exec`
//! and then execs a command inside the new namespace(s).
//!
//! Usage: `unshare [--uts] [--ipc] [--net] [--pid] [--mnt] [--user] <cmd> [args...]`
use std::ffi::CString;

use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!(
            "Usage: {} [--uts] [--ipc] [--net] [--pid] [--mnt] [--user] <cmd> [args...]",
            args[0]
        );
    }

    let mut flags: i32 = 0;
    let mut cmd_start = 1;

    for (i, arg) in args[1..].iter().enumerate() {
        match arg.as_str() {
            "--uts" => flags |= libc::CLONE_NEWUTS,
            "--ipc" => flags |= libc::CLONE_NEWIPC,
            "--net" => flags |= libc::CLONE_NEWNET,
            "--pid" => flags |= libc::CLONE_NEWPID,
            "--mnt" => flags |= libc::CLONE_NEWNS,
            "--user" => flags |= libc::CLONE_NEWUSER,
            _ => {
                cmd_start = i + 1;
                break;
            }
        }
        cmd_start = i + 2;
    }

    if cmd_start >= args.len() {
        bail!("No command specified after namespace flags");
    }

    if flags != 0 {
        // SAFETY: unshare(2) with namespace flags; caller must have CAP_SYS_ADMIN
        // for most namespaces (CLONE_NEWUSER is unprivileged).
        let ret = unsafe { libc::unshare(flags) };
        anyhow::ensure!(
            ret == 0,
            "unshare failed: {}",
            std::io::Error::last_os_error()
        );
    }

    let cmd = CString::new(args[cmd_start].as_str()).context("CString")?;
    let cmd_args: Vec<CString> = args[cmd_start..]
        .iter()
        .map(|s| CString::new(s.as_str()).unwrap())
        .collect();
    let argv_refs: Vec<&CString> = cmd_args.iter().collect();
    let _ = nix::unistd::execvp(&cmd, &argv_refs);
    unreachable!("execvp returned");
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_unshare_flag_combinations() {
        // Verify all flag constants are accessible.
        let combined = libc::CLONE_NEWUTS
            | libc::CLONE_NEWIPC
            | libc::CLONE_NEWNET
            | libc::CLONE_NEWPID
            | libc::CLONE_NEWNS
            | libc::CLONE_NEWUSER;
        assert_ne!(combined, 0);
    }
}
