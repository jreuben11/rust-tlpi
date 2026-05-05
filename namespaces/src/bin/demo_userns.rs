//! TLPI §44.3 — `CLONE_NEWUSER` UID/GID mapping `[A]`.
//!
//! User namespaces (Linux 3.8+) allow unprivileged processes to create new
//! namespaces in which they appear to be UID 0 (root).  The kernel maintains
//! a mapping from the namespace-internal UIDs to the host UIDs.  Mappings are
//! written to `/proc/<pid>/uid_map` and `/proc/<pid>/gid_map`.
//!
//! This binary creates a child in a new user namespace and writes a simple
//! 1:1 mapping (child UID 0 → host UID of the calling process), then shows
//! the effective credentials inside the namespace.
//!
//! Usage: `demo_userns`
use anyhow::{Context, Result};

fn run() -> Result<()> {
    println!(
        "Parent UID={} GID={}",
        rustix::process::getuid(),
        rustix::process::getgid()
    );

    // Create a pipe so the child can wait for uid_map/gid_map to be written.
    let (pipe_read, pipe_write) = nix::unistd::pipe().context("pipe")?;

    // SAFETY: fork in single-threaded context.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => {
            drop(pipe_read);

            // Write uid_map: map child namespace UID 0 → parent UID.
            let uid_map = format!("0 {} 1\n", rustix::process::getuid().as_raw());
            std::fs::write(format!("/proc/{}/uid_map", child.as_raw()), &uid_map)
                .context("write uid_map")?;

            // Deny setgroups before writing gid_map (required on Linux 3.19+).
            std::fs::write(format!("/proc/{}/setgroups", child.as_raw()), "deny")
                .context("write setgroups")?;

            let gid_map = format!("0 {} 1\n", rustix::process::getgid().as_raw());
            std::fs::write(format!("/proc/{}/gid_map", child.as_raw()), &gid_map)
                .context("write gid_map")?;

            // Signal child that mappings are ready.
            nix::unistd::write(&pipe_write, b"x").context("write pipe")?;
            drop(pipe_write);

            nix::sys::wait::waitpid(child, None).context("waitpid")?;
            println!("Parent: child exited");
        }

        nix::unistd::ForkResult::Child => {
            drop(pipe_write);

            // Enter a new user namespace — this succeeds without capabilities.
            // SAFETY: CLONE_NEWUSER is unprivileged; safe in single-threaded child.
            let ret = unsafe { libc::unshare(libc::CLONE_NEWUSER) };
            if ret != 0 {
                eprintln!(
                    "unshare(CLONE_NEWUSER) failed: {}",
                    std::io::Error::last_os_error()
                );
                std::process::exit(1);
            }

            // Wait for parent to write UID/GID mappings.
            let mut buf = [0u8; 1];
            let _ = nix::unistd::read(rustix::fd::AsRawFd::as_raw_fd(&pipe_read), &mut buf);
            drop(pipe_read);

            let uid = rustix::process::getuid();
            let gid = rustix::process::getgid();
            println!("Child inside user namespace: UID={uid} GID={gid}");
            std::process::exit(0);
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
    fn test_getuid_gid_consistent() {
        // uid and gid reads should not panic.
        let uid = rustix::process::getuid();
        let gid = rustix::process::getgid();
        // uid/gid are valid (non-negative raw values by construction).
        let _ = uid.as_raw();
        let _ = gid.as_raw();
    }
}
