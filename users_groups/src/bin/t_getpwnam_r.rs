//! TLPI §8.4 — Thread-safe `getpwnam_r(3)` via `nix::unistd::User::from_name`.
//!
//! `getpwnam_r(3)` is the reentrant/thread-safe version of `getpwnam(3)`.
//! Instead of returning a pointer to a static buffer, it writes into a
//! caller-provided buffer, making it safe to call from multiple threads
//! simultaneously.
//!
//! The nix crate's `User::from_name` wraps `getpwnam_r` with a safe Rust API:
//! it allocates a buffer of appropriate size and returns an owned `User` struct.
//! The caller does not need to manage buffer sizes or retry on `ERANGE`.
//!
//! This is the recommended API for looking up user information by name in
//! production code.  Use it instead of `getpwnam` in any multi-threaded program.
//!
//! Key function: `getpwnam_r(3)`. Crate: `nix::unistd::User::from_name`.
//!
//! Usage: `t_getpwnam_r username`
use anyhow::Result;
use nix::unistd::User;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} username", args[0]);

    match User::from_name(&args[1]).map_err(|e| anyhow::anyhow!("getpwnam_r: {e}"))? {
        None => println!("User '{}' not found", args[1]),
        Some(u) => println!(
            "name={}  uid={}  gid={}  dir={}  shell={}",
            u.name,
            u.uid,
            u.gid,
            u.dir.display(),
            u.shell.display(),
        ),
    }
    Ok(())
}
