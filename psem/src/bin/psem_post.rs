//! TLPI §53.5 — Increment (post) a POSIX named semaphore (`psem_post`).
//!
//! `sem_post(3)` atomically increments the semaphore value, waking one blocked
//! `sem_wait(3)` caller if any.  It is async-signal-safe and may be called from
//! signal handlers.  This is the releasing side of mutual exclusion.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `psem_post /sem-name`
use std::ffi::CString;

use anyhow::{Context, Result};

fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}

fn sem_post_named(name: &str) -> Result<()> {
    let cname = CString::new(name).context("invalid name")?;
    // SAFETY: sem_open with O_RDWR opens an existing named semaphore.
    let sem = unsafe { libc::sem_open(cname.as_ptr(), libc::O_RDWR) };
    if sem == sem_failed() {
        return Err(anyhow::anyhow!(
            "sem_open: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: sem is a valid descriptor.
    let rc = unsafe { libc::sem_post(sem) };
    // SAFETY: sem is valid.
    unsafe { libc::sem_close(sem) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "sem_post: {}",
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
    sem_post_named(&args[1])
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
        format!("/tlpi-test-{}-psempost", std::process::id())
    }

    #[test]
    fn test_post_increments_value() {
        let name = unique_name();
        let cname = CString::new(name.as_str()).unwrap();
        // Create with value 0.
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 0u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        sem_post_named(&name).expect("post");
        // Verify value is now 1.
        let sem2 = unsafe { libc::sem_open(cname.as_ptr(), libc::O_RDWR) };
        let mut val = 0i32;
        // SAFETY: sem2 is valid; sem_getvalue fills val.
        unsafe { libc::sem_getvalue(sem2, &raw mut val) };
        unsafe { libc::sem_close(sem2) };
        unsafe { libc::sem_unlink(cname.as_ptr()) };
        assert_eq!(val, 1);
    }
}
