//! TLPI §53.5 — Get the current value of a POSIX named semaphore (`psem_getvalue`).
//!
//! `sem_getvalue(3)` retrieves the current integer count of a semaphore.  On
//! Linux, if the semaphore value is zero and threads are blocked in `sem_wait`,
//! the returned value may be zero or a negative number (implementation-defined).
//! Useful for debugging resource-counting semaphores.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `psem_getvalue /sem-name`
use std::ffi::CString;

use anyhow::{Context, Result};

fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}

fn sem_getvalue_named(name: &str) -> Result<i32> {
    let cname = CString::new(name).context("invalid name")?;
    // SAFETY: sem_open with O_RDONLY opens an existing named semaphore read-only.
    let sem = unsafe { libc::sem_open(cname.as_ptr(), libc::O_RDONLY) };
    if sem == sem_failed() {
        return Err(anyhow::anyhow!(
            "sem_open: {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut val = 0i32;
    // SAFETY: sem is valid; sem_getvalue fills val with the current count.
    let rc = unsafe { libc::sem_getvalue(sem, &raw mut val) };
    // SAFETY: sem is valid.
    unsafe { libc::sem_close(sem) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "sem_getvalue: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(val)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /sem-name", args[0]);
    }
    let val = sem_getvalue_named(&args[1])?;
    println!("{val}");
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
    use std::ffi::CString;

    use super::*;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-psemgetval", std::process::id())
    }

    #[test]
    fn test_getvalue_returns_initial_value() {
        let name = unique_name();
        let cname = CString::new(name.as_str()).unwrap();
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 3u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        let val = sem_getvalue_named(&name).expect("getvalue");
        unsafe { libc::sem_unlink(cname.as_ptr()) };
        assert_eq!(val, 3);
    }
}
