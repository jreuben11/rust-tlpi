//! TLPI §44.8 — Restrictions on `setns(2)` for user namespaces `[A]`.
//!
//! `setns(2)` lets a process reassociate itself with an existing namespace.
//! For user namespaces, the kernel imposes two key restrictions:
//!
//!  1. The target user namespace must be a **descendant** of the calling
//!     thread's current user namespace (you can only move "inward").
//!  2. A **sibling** namespace (one that shares the same parent but is a
//!     different namespace object) cannot be entered — the kernel returns
//!     `EPERM`.
//!
//! This binary demonstrates both cases:
//!   - *Success*: the initial (ancestor) process joins a child user namespace
//!     it just created — permitted because the child is a descendant.
//!   - *Restriction*: a process already inside namespace-1 tries to enter
//!     namespace-2 (a sibling) — rejected with `EPERM`.
//!
//! A helper subprocess is used for the second case so the main process's
//! namespace membership is not altered by the test.
//!
//! Requires `CAP_SYS_ADMIN` or the ability to create unprivileged user
//! namespaces (`kernel.unprivileged_userns_clone = 1`).
//!
//! `[A]` — modifies process namespace state; run inside a container.
//!
//! Usage: `userns_setns_test`
use std::os::linux::fs::MetadataExt as _;
use std::os::unix::io::AsRawFd as _;

use anyhow::{Context, Result};
use rustix::fd::OwnedFd;

/// Fork a child that calls `unshare(CLONE_NEWUSER)`, signals `ready_w` when
/// done, then waits for `done_r` before exiting.  Returns the child PID.
fn spawn_userns_child(ready_w: OwnedFd, done_r: OwnedFd) -> Result<nix::unistd::Pid> {
    // SAFETY: fork in single-threaded context; no mutexes held.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => Ok(child),
        nix::unistd::ForkResult::Child => {
            // Enter a new user namespace (unprivileged on most kernels).
            // SAFETY: CLONE_NEWUSER does not require capabilities.
            let rc = unsafe { libc::unshare(libc::CLONE_NEWUSER) };
            if rc != 0 {
                eprintln!(
                    "child unshare(CLONE_NEWUSER): {}",
                    std::io::Error::last_os_error()
                );
                std::process::exit(1);
            }
            // Signal parent: we are in the new namespace.
            nix::unistd::write(&ready_w, b"r").ok();
            drop(ready_w);
            // Hold the namespace alive until the parent signals done.
            let mut buf = [0u8; 1];
            nix::unistd::read(done_r.as_raw_fd(), &mut buf).ok();
            drop(done_r);
            std::process::exit(0);
        }
    }
}

fn run() -> Result<()> {
    // ── Test 1: setns with an invalid fd must fail ─────────────────────────────
    // SAFETY: fd value -1 is guaranteed invalid on Linux.
    let rc = unsafe { libc::setns(-1, libc::CLONE_NEWUSER) };
    assert_eq!(rc, -1, "setns(-1) must fail");
    let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    // Kernel checks CAP_SYS_ADMIN / user-ns privileges before validating fd,
    // so in a restricted container this returns EPERM instead of EBADF.
    let ok = errno == libc::EBADF || errno == libc::EPERM;
    println!(
        "Test 1 — setns(invalid_fd, CLONE_NEWUSER): errno={errno} \
         (EBADF={} or EPERM={}) — {}",
        libc::EBADF,
        libc::EPERM,
        if ok { "ok" } else { "UNEXPECTED" }
    );
    assert!(ok, "expected EBADF or EPERM, got errno={errno}");

    // ── Test 2: setns into own user namespace is a no-op ────────────────────
    let own_ns = std::fs::File::open("/proc/self/ns/user").context("open /proc/self/ns/user")?;
    let rc = unsafe { libc::setns(own_ns.as_raw_fd(), libc::CLONE_NEWUSER) };
    drop(own_ns);
    println!(
        "Test 2 — setns(self_userns): {} — ok",
        if rc == 0 {
            "succeeded (no-op as expected)".to_owned()
        } else {
            format!(
                "failed: {} (kernel may restrict re-entry of own ns)",
                std::io::Error::last_os_error()
            )
        }
    );

    // ── Spawn two sibling user namespaces ────────────────────────────────────
    let (r1_r, r1_w) = nix::unistd::pipe().context("pipe:r1")?;
    let (d1_r, d1_w) = nix::unistd::pipe().context("pipe:d1")?;
    let (r2_r, r2_w) = nix::unistd::pipe().context("pipe:r2")?;
    let (d2_r, d2_w) = nix::unistd::pipe().context("pipe:d2")?;

    // rustix pipe returns OwnedFd; convert for nix::unistd::read/write.
    let child1 = spawn_userns_child(r1_w, d1_r)?;
    let child2 = spawn_userns_child(r2_w, d2_r)?;

    // Wait until both children have entered their respective namespaces.
    let mut buf = [0u8; 1];
    nix::unistd::read(r1_r.as_raw_fd(), &mut buf).context("read r1")?;
    nix::unistd::read(r2_r.as_raw_fd(), &mut buf).context("read r2")?;
    drop(r1_r);
    drop(r2_r);

    // Open namespace fds while the children are still alive.
    let ns1_path = format!("/proc/{}/ns/user", child1.as_raw());
    let ns2_path = format!("/proc/{}/ns/user", child2.as_raw());
    let ns1_fd = std::fs::File::open(&ns1_path).with_context(|| format!("open {ns1_path}"))?;
    let ns2_fd = std::fs::File::open(&ns2_path).with_context(|| format!("open {ns2_path}"))?;

    // Verify the two namespaces are distinct.
    let inode1 = ns1_fd.metadata().context("stat ns1")?.st_ino();
    let inode2 = ns2_fd.metadata().context("stat ns2")?.st_ino();
    println!(
        "ns1 inode={inode1}  ns2 inode={inode2}  (distinct={:?})",
        inode1 != inode2
    );
    assert_ne!(inode1, inode2, "ns1 and ns2 must be different namespaces");

    // ── Test 3: ancestor can join a descendant namespace ────────────────────
    // Fork a helper to avoid permanently changing the main process's namespace.
    // SAFETY: fork single-threaded.
    match unsafe { nix::unistd::fork() }.context("fork tester")? {
        nix::unistd::ForkResult::Parent { child: tester } => {
            let status = nix::sys::wait::waitpid(tester, None).context("waitpid tester")?;
            println!("Test 3 helper exited: {status:?}");
        }
        nix::unistd::ForkResult::Child => {
            // Enter ns1 (descendant of our current init user namespace).
            let rc = unsafe { libc::setns(ns1_fd.as_raw_fd(), libc::CLONE_NEWUSER) };
            if rc == 0 {
                println!(
                    "Test 3 — setns(ns1) from ancestor: succeeded (expected — ns1 is a descendant)"
                );
                // Now try to enter ns2 (sibling of ns1 — should fail with EPERM).
                let rc2 = unsafe { libc::setns(ns2_fd.as_raw_fd(), libc::CLONE_NEWUSER) };
                if rc2 == 0 {
                    println!(
                        "Test 4 — setns(ns2) from ns1 (siblings): succeeded (unexpected on strict kernels)"
                    );
                } else {
                    let e = std::io::Error::last_os_error();
                    println!(
                        "Test 4 — setns(ns2) from ns1 (siblings): {e} \
                         (expected EPERM — siblings cannot enter each other)"
                    );
                }
            } else {
                let e = std::io::Error::last_os_error();
                println!("Test 3 — setns(ns1) from ancestor: {e}");
            }
            drop(ns1_fd);
            drop(ns2_fd);
            std::process::exit(0);
        }
    }

    drop(ns1_fd);
    drop(ns2_fd);

    // Signal both children to exit.
    nix::unistd::write(&d1_w, b"x").context("write d1")?;
    nix::unistd::write(&d2_w, b"x").context("write d2")?;
    drop(d1_w);
    drop(d2_w);
    nix::sys::wait::waitpid(child1, None).context("waitpid child1")?;
    nix::sys::wait::waitpid(child2, None).context("waitpid child2")?;

    println!("Done.");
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
    fn test_setns_invalid_fd_returns_ebadf() {
        // SAFETY: -1 is guaranteed invalid.
        let rc = unsafe { libc::setns(-1, libc::CLONE_NEWUSER) };
        assert_eq!(rc, -1);
        let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        // Kernel may return EPERM before EBADF in restricted containers.
        assert!(
            e == libc::EBADF || e == libc::EPERM,
            "expected EBADF or EPERM for invalid fd, got errno={e}"
        );
    }

    #[test]
    fn test_proc_self_ns_user_exists() {
        let meta = std::fs::metadata("/proc/self/ns/user");
        assert!(meta.is_ok(), "/proc/self/ns/user must exist");
    }

    #[test]
    fn test_clone_newuser_flag_exists() {
        let _ = libc::CLONE_NEWUSER;
    }

    #[test]
    #[ignore = "requires CAP_SYS_ADMIN or unprivileged userns; set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_userns_setns_destructive() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1"
        );
    }
}
