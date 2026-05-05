//! TLPI §53.5 — Non-blocking decrement of a POSIX named semaphore (`psem_trywait`).
//!
//! `sem_trywait(3)` is the non-blocking variant of `sem_wait(3)`.  If the
//! semaphore value is zero it returns immediately with `EAGAIN` rather than
//! blocking.  Useful for polling-style resource acquisition.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `psem_trywait /sem-name`
use std::ffi::CString;

use anyhow::{Context, Result};

fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}

fn sem_trywait_named(name: &str) -> Result<()> {
    let cname = CString::new(name).context("invalid name")?;
    // SAFETY: sem_open with O_RDWR opens an existing named semaphore.
    let sem = unsafe { libc::sem_open(cname.as_ptr(), libc::O_RDWR) };
    if sem == sem_failed() {
        return Err(anyhow::anyhow!(
            "sem_open: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: sem is a valid descriptor; sem_trywait is non-blocking.
    let rc = unsafe { libc::sem_trywait(sem) };
    // SAFETY: sem is valid.
    unsafe { libc::sem_close(sem) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "sem_trywait: {}",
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
    sem_trywait_named(&args[1])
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
        format!("/tlpi-test-{}-psemtrywait", std::process::id())
    }

    #[test]
    fn test_trywait_succeeds_when_positive() {
        let name = unique_name();
        let cname = CString::new(name.as_str()).unwrap();
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 1u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        sem_trywait_named(&name).expect("trywait");
        unsafe { libc::sem_unlink(cname.as_ptr()) };
    }

    #[test]
    fn test_trywait_fails_when_zero() {
        let name = unique_name() + "z";
        let cname = CString::new(name.as_str()).unwrap();
        // Create with value 0 — trywait should return EAGAIN.
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 0u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        let result = sem_trywait_named(&name);
        unsafe { libc::sem_unlink(cname.as_ptr()) };
        assert!(result.is_err());
    }
}
