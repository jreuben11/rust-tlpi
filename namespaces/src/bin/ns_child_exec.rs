//! TLPI §44.6 — Clone into multiple namespaces then exec a command `[A]`.
//!
//! Uses `clone(2)` flags to put a child process into one or more new namespaces
//! before exec'ing a target command.  Equivalent to `unshare(1)` from
//! `util-linux`.  Supported flags:
//!   `--uts`   — `CLONE_NEWUTS`  (hostname)
//!   `--ipc`   — `CLONE_NEWIPC`  (`SysV` IPC)
//!   `--net`   — `CLONE_NEWNET`  (network stack)
//!   `--pid`   — `CLONE_NEWPID`  (PID numbering; requires `simple_init` as PID 1)
//!   `--mnt`   — `CLONE_NEWNS`   (mount points)
//!   `--user`  — `CLONE_NEWUSER` (UID/GID mapping)
//!
//! Usage: `ns_child_exec [--uts] [--ipc] [--net] [--pid] [--mnt] [--user] <cmd> [args...]`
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
        bail!("No command specified");
    }

    // SAFETY: fork in single-threaded context.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => {
            let status = nix::sys::wait::waitpid(child, None).context("waitpid")?;
            println!("child: {status:?}");
        }
        nix::unistd::ForkResult::Child => {
            if flags != 0 {
                // SAFETY: unshare(2) with the requested namespace flags.
                let ret = unsafe { libc::unshare(flags) };
                if ret != 0 {
                    eprintln!("unshare failed: {}", std::io::Error::last_os_error());
                    std::process::exit(1);
                }
            }

            let cmd = CString::new(args[cmd_start].as_str()).unwrap();
            let cmd_args: Vec<CString> = args[cmd_start..]
                .iter()
                .map(|s| CString::new(s.as_str()).unwrap())
                .collect();
            let argv_refs: Vec<&CString> = cmd_args.iter().collect();
            let _ = nix::unistd::execvp(&cmd, &argv_refs);
            unreachable!("execvp returned");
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

#[cfg(test)]
mod tests {
    #[test]
    fn test_clone_flags_constants_exist() {
        // Verify the libc constants are reachable.
        let _ = libc::CLONE_NEWUTS
            | libc::CLONE_NEWIPC
            | libc::CLONE_NEWNET
            | libc::CLONE_NEWPID
            | libc::CLONE_NEWNS
            | libc::CLONE_NEWUSER;
    }
}
