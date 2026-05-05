//! TLPI §3.1 / Appendix — `gettimeofday(2)` and vDSO latency measurement.
//!
//! The kernel maps the vDSO (virtual dynamic shared object) into every
//! process's address space.  On x86-64, `gettimeofday(2)` and
//! `clock_gettime(2)` are implemented entirely in userspace via the vDSO
//! — no syscall transition occurs, making them ~10–20× faster than a
//! genuine syscall.
//!
//! This binary calls `gettimeofday` in a tight loop and reports the
//! measured per-call latency in nanoseconds, illustrating the benefit of
//! the vDSO optimisation.
//!
//! Usage: `gettimeofday [<iterations>]`  (default: `1_000_000`)
use anyhow::{Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 2 {
        bail!("Usage: {} [<iterations>]", args[0]);
    }
    let iters: u64 = if args.len() == 2 {
        args[1]
            .parse()
            .map_err(|_| anyhow::anyhow!("invalid iterations"))?
    } else {
        1_000_000
    };

    let start = std::time::Instant::now();

    let mut tv = libc::timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    for _ in 0..iters {
        // SAFETY: &raw mut tv is a valid pointer to a zeroed timeval; timezone arg is NULL.
        let ret = unsafe { libc::gettimeofday(&raw mut tv, std::ptr::null_mut()) };
        debug_assert_eq!(ret, 0);
    }

    let elapsed = start.elapsed();
    let ns_per_call = elapsed.as_nanos() / u128::from(iters);

    println!("gettimeofday: {iters} calls in {elapsed:.3?}");
    println!("  ≈ {ns_per_call} ns/call (includes loop overhead)");

    // Show the last timestamp returned.
    let secs = tv.tv_sec;
    let usecs = tv.tv_usec;
    println!("Last result: {secs}.{usecs:06} (seconds since epoch)");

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
    fn test_gettimeofday_returns_nonzero_time() {
        let mut tv = libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        };
        // SAFETY: valid timeval pointer; NULL timezone.
        let ret = unsafe { libc::gettimeofday(&raw mut tv, std::ptr::null_mut()) };
        assert_eq!(ret, 0);
        assert!(tv.tv_sec > 0, "tv_sec should be a positive Unix timestamp");
    }

    #[test]
    fn test_gettimeofday_advances() {
        let mut t1 = libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        };
        let mut t2 = libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        };
        // SAFETY: valid pointers; NULL timezone.
        unsafe {
            libc::gettimeofday(&raw mut t1, std::ptr::null_mut());
            libc::gettimeofday(&raw mut t2, std::ptr::null_mut());
        }
        let us1 = t1.tv_sec * 1_000_000 + t1.tv_usec;
        let us2 = t2.tv_sec * 1_000_000 + t2.tv_usec;
        assert!(us2 >= us1, "time must be monotonically non-decreasing");
    }
}
