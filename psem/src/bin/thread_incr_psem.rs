//! TLPI §53.6 — Increment a shared counter using a POSIX named semaphore (`thread_incr_psem`).
//!
//! Two threads each increment a shared counter `LOOPS` times, using a named
//! semaphore as a mutex.  `sem_wait` / `sem_post` bracket the critical section.
//! This illustrates using semaphores for mutual exclusion (binary semaphore).
//!
//! Unlike unnamed semaphores, the named semaphore outlives the process; it must
//! be unlinked after use.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `thread_incr_psem /sem-name loops`
use std::ffi::CString;
use std::sync::Arc;

use anyhow::{Context, Result};

fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}

/// A trivial RAII guard that wraps a `*mut sem_t` and calls `sem_close` on drop.
struct SemGuard(*mut libc::sem_t);

impl Drop for SemGuard {
    fn drop(&mut self) {
        // SAFETY: pointer was obtained from a successful sem_open call.
        unsafe { libc::sem_close(self.0) };
    }
}

// SAFETY: The raw pointer is only used through the SemGuard, which serialises
// access via sem_wait/sem_post — no concurrent raw-pointer reads or writes.
unsafe impl Send for SemGuard {}
unsafe impl Sync for SemGuard {}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        anyhow::bail!("Usage: {} /sem-name loops", args[0]);
    }
    let name = &args[1];
    let loops: usize = args[2].parse().context("loops")?;
    let cname = CString::new(name.as_str()).context("invalid name")?;

    // Create binary semaphore (value 1 = unlocked).
    let sem =
        unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 1u32) };
    if sem == sem_failed() {
        anyhow::bail!("sem_open: {}", std::io::Error::last_os_error());
    }
    let sem_guard = Arc::new(SemGuard(sem));

    let counter = Arc::new(std::sync::atomic::AtomicU64::new(0));

    let mut handles = Vec::new();
    for _ in 0..2 {
        let sg = Arc::clone(&sem_guard);
        let ctr = Arc::clone(&counter);
        let handle = std::thread::spawn(move || {
            for _ in 0..loops {
                // SAFETY: sem pointer is valid for the lifetime of the Arc.
                unsafe { libc::sem_wait(sg.0) };
                let v = ctr.load(std::sync::atomic::Ordering::Relaxed);
                ctr.store(v + 1, std::sync::atomic::Ordering::Relaxed);
                // SAFETY: sem pointer is valid.
                unsafe { libc::sem_post(sg.0) };
            }
        });
        handles.push(handle);
    }
    for h in handles {
        h.join().expect("thread panicked");
    }
    println!(
        "counter = {}",
        counter.load(std::sync::atomic::Ordering::Relaxed)
    );

    // Unlink after all threads have finished.
    // SAFETY: cname is a valid C string.
    unsafe { libc::sem_unlink(cname.as_ptr()) };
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
    use super::*;

    #[test]
    fn test_mutex_correctness() {
        let name = format!("/tlpi-test-{}-tincr", std::process::id());
        let cname = CString::new(name.as_str()).unwrap();
        let loops = 10_000usize;

        let sem =
            unsafe { libc::sem_open(cname.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o600u32, 1u32) };
        assert_ne!(sem, sem_failed());
        let sem_guard = Arc::new(SemGuard(sem));
        let counter = Arc::new(std::sync::atomic::AtomicU64::new(0));

        let mut handles = Vec::new();
        for _ in 0..2 {
            let sg = Arc::clone(&sem_guard);
            let ctr = Arc::clone(&counter);
            handles.push(std::thread::spawn(move || {
                for _ in 0..loops {
                    // SAFETY: sem pointer is valid for the lifetime of the Arc.
                    unsafe { libc::sem_wait(sg.0) };
                    let v = ctr.load(std::sync::atomic::Ordering::Relaxed);
                    ctr.store(v + 1, std::sync::atomic::Ordering::Relaxed);
                    // SAFETY: sem pointer is valid.
                    unsafe { libc::sem_post(sg.0) };
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        unsafe { libc::sem_unlink(cname.as_ptr()) };
        assert_eq!(
            counter.load(std::sync::atomic::Ordering::Relaxed),
            (loops * 2) as u64
        );
    }
}
