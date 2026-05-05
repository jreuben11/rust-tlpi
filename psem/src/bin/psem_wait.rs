//! TLPI §53.5 — Decrement (wait on) a POSIX named semaphore (`psem_wait`).
//!
//! `sem_wait(3)` blocks until the semaphore value is greater than zero, then
//! atomically decrements it.  This demonstrates the acquiring side of mutual
//! exclusion or resource counting via POSIX named semaphores.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `psem_wait /sem-name`
use std::ffi::CString;

use anyhow::{Context, Result};

fn sem_wait_named(name: &str) -> Result<()> {
    let cname = CString::new(name).context("invalid name")?;
    // SAFETY: sem_open(3) with O_RDWR opens an existing semaphore.
    let sem = unsafe { libc::sem_open(cname.as_ptr(), libc::O_RDWR) };
    if sem == sem_failed() {
        return Err(anyhow::anyhow!(
            "sem_open: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: sem is a valid semaphore pointer from sem_open.
    let rc = unsafe { libc::sem_wait(sem) };
    // SAFETY: sem is valid; close after operation.
    unsafe { libc::sem_close(sem) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "sem_wait: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /sem-name", args[0]);
    }
    sem_wait_named(&args[1])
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
        format!("/tlpi-test-{}-psemwait", std::process::id())
    }

    #[test]
    fn test_wait_decrements_value() {
        let name = unique_name();
        let cname = CString::new(name.as_str()).unwrap();
        // Create with value 1.
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 1u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        // Wait should succeed (decrement from 1 to 0).
        sem_wait_named(&name).expect("wait");
        // Clean up.
        unsafe { libc::sem_unlink(cname.as_ptr()) };
    }

    #[test]
    fn test_wait_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(sem_wait_named(&name).is_err());
    }
}
