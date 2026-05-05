//! TLPI §53.3 — Unlink (remove) a POSIX named semaphore (`psem_unlink`).
//!
//! `sem_unlink(3)` removes the semaphore's filesystem name.  Open descriptors
//! remain valid until closed (analogous to `unlink(2)` for regular files).
//! The semaphore is destroyed once the last descriptor is closed.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `psem_unlink /sem-name`
use std::ffi::CString;

use anyhow::{Context, Result};

fn sem_unlink_named(name: &str) -> Result<()> {
    let cname = CString::new(name).context("invalid name")?;
    // SAFETY: sem_unlink removes the named semaphore; the name must be a valid C string.
    let rc = unsafe { libc::sem_unlink(cname.as_ptr()) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "sem_unlink: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /sem-name", args[0]);
    }
    sem_unlink_named(&args[1])
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::CString;

    use super::*;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-psemunlink", std::process::id())
    }

    #[test]
    fn test_unlink_existing() {
        let name = unique_name();
        let cname = CString::new(name.as_str()).unwrap();
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 0u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        sem_unlink_named(&name).expect("unlink");
    }

    #[test]
    fn test_unlink_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(sem_unlink_named(&name).is_err());
    }
}
