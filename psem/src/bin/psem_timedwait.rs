//! TLPI §53.5 — Timed decrement of a POSIX named semaphore (`psem_timedwait`).
//!
//! `sem_timedwait(3)` blocks until the semaphore value becomes positive or the
//! absolute timeout (CLOCK_REALTIME) elapses.  On timeout it returns `ETIMEDOUT`.
//! The timeout is an absolute `timespec`, not a relative interval.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `psem_timedwait /sem-name secs`
use std::ffi::CString;

use anyhow::{Context, Result};

fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}

fn sem_timedwait_named(name: &str, timeout_secs: u64) -> Result<()> {
    let cname = CString::new(name).context("invalid name")?;
    // SAFETY: sem_open with O_RDWR opens an existing named semaphore.
    let sem = unsafe { libc::sem_open(cname.as_ptr(), libc::O_RDWR) };
    if sem == sem_failed() {
        return Err(anyhow::anyhow!(
            "sem_open: {}",
            std::io::Error::last_os_error()
        ));
    }

    // Compute absolute deadline: now + timeout_secs.
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: clock_gettime fills now with the current CLOCK_REALTIME value.
    unsafe { libc::clock_gettime(libc::CLOCK_REALTIME, &raw mut now) };
    let abs_timeout = libc::timespec {
        tv_sec: now.tv_sec + timeout_secs as libc::time_t,
        tv_nsec: now.tv_nsec,
    };

    // SAFETY: sem is valid; abs_timeout is a properly initialised timespec.
    let rc = unsafe { libc::sem_timedwait(sem, &raw const abs_timeout) };
    // SAFETY: sem is valid.
    unsafe { libc::sem_close(sem) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "sem_timedwait: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        anyhow::bail!("Usage: {} /sem-name secs", args[0]);
    }
    let secs: u64 = args[2].parse().context("secs")?;
    sem_timedwait_named(&args[1], secs)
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
        format!("/tlpi-test-{}-psemtw", std::process::id())
    }

    #[test]
    fn test_timedwait_succeeds_when_positive() {
        let name = unique_name();
        let cname = CString::new(name.as_str()).unwrap();
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 1u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        sem_timedwait_named(&name, 5).expect("timedwait");
        unsafe { libc::sem_unlink(cname.as_ptr()) };
    }

    #[test]
    fn test_timedwait_times_out() {
        let name = unique_name() + "to";
        let cname = CString::new(name.as_str()).unwrap();
        // Value 0 — timedwait with 0-second timeout should return ETIMEDOUT immediately.
        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 0u32) };
        assert_ne!(sem, std::ptr::null_mut::<libc::sem_t>());
        unsafe { libc::sem_close(sem) };
        let result = sem_timedwait_named(&name, 0);
        unsafe { libc::sem_unlink(cname.as_ptr()) };
        assert!(result.is_err());
    }
}
