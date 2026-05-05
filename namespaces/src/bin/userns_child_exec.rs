//! TLPI §44.3 — Create a user namespace, write UID/GID map, then exec a command `[A]`.
//!
//! `userns_child_exec` combines the user-namespace creation from `demo_userns`
//! with the exec-in-namespace pattern from `ns_child_exec`.  It:
//!
//!   1. Optionally creates a new user namespace (`-U`) so the child appears
//!      to have UID 0 / GID 0 inside it.
//!   2. Optionally creates other namespace types (`-u` UTS, `-i` IPC, `-m` mnt,
//!      `-p` PID, `-n` net) by passing flags to `unshare(2)`.
//!   3. After the child calls `unshare`, the parent writes the UID/GID map
//!      (`/proc/<child>/uid_map`, `/proc/<child>/gid_map`), then signals the
//!      child to proceed to exec the given command.
//!
//! Unlike `demo_userns` (which just shows credentials) and `ns_child_exec`
//! (which forks then execs without user-namespace mapping), this binary wires
//! both together — the exec'd command runs with mapped credentials.
//!
//! `[A]` — creates namespaces; run inside a container.
//!
//! Usage: `userns_child_exec [-Uuimnp] <cmd> [args...]`
//!   -U  create `CLONE_NEWUSER` namespace
//!   -u  create `CLONE_NEWUTS` namespace
//!   -i  create `CLONE_NEWIPC` namespace
//!   -m  create `CLONE_NEWNS`  namespace
//!   -n  create `CLONE_NEWNET` namespace
//!   -p  create `CLONE_NEWPID` namespace
use std::ffi::CString;
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result, bail};

fn parse_flags(flag_str: &str) -> Result<(i32, bool)> {
    let mut flags = 0i32;
    let mut want_userns = false;
    for ch in flag_str.chars() {
        match ch {
            'U' => want_userns = true,
            'u' => flags |= libc::CLONE_NEWUTS,
            'i' => flags |= libc::CLONE_NEWIPC,
            'm' => flags |= libc::CLONE_NEWNS,
            'n' => flags |= libc::CLONE_NEWNET,
            'p' => flags |= libc::CLONE_NEWPID,
            c => bail!("unknown namespace flag: -{c}"),
        }
    }
    if want_userns {
        flags |= libc::CLONE_NEWUSER;
    }
    Ok((flags, want_userns))
}

#[allow(clippy::similar_names)] // uid/gid naming is inherently alike
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!("Usage: {} [-Uuimnp] <cmd> [args...]", args[0]);
    }

    let (flags, want_userns, cmd_start) = if args[1].starts_with('-') {
        let (f, u) = parse_flags(&args[1][1..])?;
        (f, u, 2)
    } else {
        (0, false, 1)
    };

    if cmd_start >= args.len() {
        bail!("no command specified");
    }

    let host_uid = rustix::process::getuid().as_raw();
    let host_gid = rustix::process::getgid().as_raw();

    // Pipe: parent signals child when uid/gid maps are ready.
    let (pipe_r, pipe_w) = nix::unistd::pipe().context("pipe")?;

    // SAFETY: fork in single-threaded context.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => {
            drop(pipe_r);

            if want_userns {
                // Write uid/gid map before signalling child.
                let uid_map = format!("0 {host_uid} 1\n");
                std::fs::write(format!("/proc/{}/uid_map", child.as_raw()), &uid_map)
                    .context("write uid_map")?;
                std::fs::write(format!("/proc/{}/setgroups", child.as_raw()), "deny")
                    .context("write setgroups deny")?;
                let gid_map = format!("0 {host_gid} 1\n");
                std::fs::write(format!("/proc/{}/gid_map", child.as_raw()), &gid_map)
                    .context("write gid_map")?;
            }

            // Signal child: maps written (or not needed), proceed to exec.
            nix::unistd::write(&pipe_w, b"x").context("write pipe")?;
            drop(pipe_w);

            nix::sys::wait::waitpid(child, None).context("waitpid")?;
        }

        nix::unistd::ForkResult::Child => {
            drop(pipe_w);

            if flags != 0 {
                // SAFETY: unshare flags are valid namespace constants.
                let rc = unsafe { libc::unshare(flags) };
                if rc != 0 {
                    eprintln!("unshare(0x{flags:x}): {}", std::io::Error::last_os_error());
                    std::process::exit(1);
                }
            }

            // Wait for parent to write uid/gid maps.
            let mut buf = [0u8; 1];
            let _ = nix::unistd::read(pipe_r.as_raw_fd(), &mut buf);
            drop(pipe_r);

            let cmd = CString::new(args[cmd_start].as_str()).expect("CString cmd");
            let cstr_args: Vec<CString> = args[cmd_start..]
                .iter()
                .map(|s| CString::new(s.as_str()).unwrap())
                .collect();
            let argv_refs: Vec<&CString> = cstr_args.iter().collect();
            let _ = nix::unistd::execvp(&cmd, &argv_refs);
            eprintln!("execvp: {}", std::io::Error::last_os_error());
            std::process::exit(127);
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
    use super::parse_flags;

    #[test]
    fn test_parse_flags_empty() {
        let (flags, want_userns) = parse_flags("").unwrap();
        assert_eq!(flags, 0);
        assert!(!want_userns);
    }

    #[test]
    fn test_parse_flags_userns() {
        let (flags, want_userns) = parse_flags("U").unwrap();
        assert!(flags & libc::CLONE_NEWUSER != 0);
        assert!(want_userns);
    }

    #[test]
    fn test_parse_flags_multi() {
        let (flags, _) = parse_flags("ui").unwrap();
        assert!(flags & libc::CLONE_NEWUTS != 0);
        assert!(flags & libc::CLONE_NEWIPC != 0);
    }

    #[test]
    fn test_parse_flags_unknown_returns_err() {
        assert!(parse_flags("z").is_err());
    }

    #[test]
    #[ignore = "forks and creates namespaces; run with TLPI_ALLOW_DESTRUCTIVE=1 in a container"]
    fn test_userns_child_exec_destructive() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a container"
        );
    }
}
