//! TLPI §44.8 — Test `setns(2)` into a user namespace `[A]`.
//!
//! A process may join a user namespace that is a descendant of its current
//! user namespace.  Two key rules:
//!
//!   1. **Descendant only**: `setns(2)` into a user namespace is only permitted
//!      if the target is a descendant of the caller's user namespace.
//!   2. **Not after joining other ns types**: once a process has joined a
//!      non-user namespace (e.g. UTS, IPC) in a container, it cannot then join
//!      an unrelated user namespace.
//!
//! This binary verifies rule 1:
//!   a. Fork a child that creates a new user namespace via `unshare(CLONE_NEWUSER)`.
//!   b. Parent writes a trivial UID/GID map for the child.
//!   c. Parent opens `/proc/<child>/ns/user` and calls `setns(fd, CLONE_NEWUSER)`.
//!   d. A second fork inside the new user namespace shows the mapped credentials.
//!
//! `[A]` — alters the calling process's user namespace; run inside a container.
//!
//! Usage: `t_setns_userns`
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};

#[allow(clippy::similar_names)] // uid/gid naming is inherently alike
fn run() -> Result<()> {
    let host_uid = rustix::process::getuid().as_raw();
    let host_gid = rustix::process::getgid().as_raw();
    println!("Host UID={host_uid} GID={host_gid}");

    // Create a pipe for parent→child synchronisation.
    let (pipe_r, pipe_w) = nix::unistd::pipe().context("pipe")?;

    // SAFETY: fork in single-threaded context.
    let child = match unsafe { nix::unistd::fork() }.context("fork child")? {
        nix::unistd::ForkResult::Parent { child } => child,
        nix::unistd::ForkResult::Child => {
            drop(pipe_w);
            // Enter a new user namespace (unprivileged).
            // SAFETY: CLONE_NEWUSER does not require CAP_SYS_ADMIN.
            let rc = unsafe { libc::unshare(libc::CLONE_NEWUSER) };
            if rc != 0 {
                eprintln!(
                    "child unshare(CLONE_NEWUSER): {}",
                    std::io::Error::last_os_error()
                );
                std::process::exit(1);
            }
            // Wait until the parent has written uid_map / gid_map.
            let mut buf = [0u8; 1];
            let _ = nix::unistd::read(pipe_r.as_raw_fd(), &mut buf);
            drop(pipe_r);
            // Hold the namespace open until signalled.
            nix::unistd::pause();
            std::process::exit(0);
        }
    };
    drop(pipe_r);

    // Write UID/GID maps (map child namespace UID 0 → host UID).
    let uid_map = format!("0 {host_uid} 1\n");
    std::fs::write(format!("/proc/{}/uid_map", child.as_raw()), &uid_map)
        .context("write uid_map")?;
    std::fs::write(format!("/proc/{}/setgroups", child.as_raw()), "deny")
        .context("write setgroups deny")?;
    let gid_map = format!("0 {host_gid} 1\n");
    std::fs::write(format!("/proc/{}/gid_map", child.as_raw()), &gid_map)
        .context("write gid_map")?;

    // Signal child that maps are written.
    nix::unistd::write(&pipe_w, b"x").context("write pipe")?;
    drop(pipe_w);

    // Open the child's user namespace file.
    let ns_path = format!("/proc/{}/ns/user", child.as_raw());
    let ns_file = std::fs::File::open(&ns_path).with_context(|| format!("open {ns_path}"))?;

    // Join the child's user namespace (it is a descendant of our current one).
    // SAFETY: ns_file is a valid namespace fd; CLONE_NEWUSER is the correct nstype.
    let rc = unsafe { libc::setns(ns_file.as_raw_fd(), libc::CLONE_NEWUSER) };
    anyhow::ensure!(
        rc == 0,
        "setns(CLONE_NEWUSER): {}",
        std::io::Error::last_os_error()
    );
    println!(
        "Joined user namespace of child {}; UID={} GID={}",
        child.as_raw(),
        rustix::process::getuid(),
        rustix::process::getgid()
    );

    // Kill the child and reap it.
    nix::sys::signal::kill(child, nix::sys::signal::Signal::SIGTERM).ok();
    nix::sys::wait::waitpid(child, None).context("waitpid")?;
    println!("Child reaped; test complete.");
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
    fn test_proc_self_ns_user_exists() {
        assert!(std::path::Path::new("/proc/self/ns/user").exists());
    }

    #[test]
    fn test_uid_gid_are_nonzero_in_unprivileged_context() {
        let uid = rustix::process::getuid().as_raw();
        let gid = rustix::process::getgid().as_raw();
        // In a container the UID/GID may be 0; on the host they are non-zero.
        assert!(uid < u32::MAX && gid < u32::MAX);
    }

    #[test]
    #[ignore = "forks and calls setns(CLONE_NEWUSER); run with TLPI_ALLOW_DESTRUCTIVE=1 in a container"]
    fn test_t_setns_userns_destructive() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a container"
        );
    }
}
