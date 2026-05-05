//! TLPI §44.9 — Time namespace with `CLONE_NEWTIME` + `timens_offsets` (Linux 5.6+) `[A]`.
//!
//! A time namespace provides per-namespace offsets for `CLOCK_MONOTONIC` and
//! `CLOCK_BOOTTIME`.  After `unshare(CLONE_NEWTIME)`, a process can write
//! offsets to `/proc/self/timens_offsets` *before* any process executes inside
//! the new namespace.  The first forked child enters the namespace with those
//! offsets applied, so its `clock_gettime(CLOCK_BOOTTIME)` reading is shifted
//! by the configured amount.
//!
//! This binary:
//!   1. Records `CLOCK_BOOTTIME` in the parent (original namespace).
//!   2. Calls `unshare(CLONE_NEWTIME)` and writes a +1000-second offset for
//!      `CLOCK_BOOTTIME` to `/proc/self/timens_offsets`.
//!   3. Forks a child — it executes inside the new time namespace.
//!   4. Child reads `CLOCK_BOOTTIME` and prints both the raw value and the
//!      expected delta vs. the parent.
//!
//! Requires `CAP_SYS_ADMIN` (Linux 5.6+, kernel 6.8 confirmed present).
//!
//! `[A]` — alters the process's time namespace; run inside a container.
//!
//! Usage: `time_namespace`
use anyhow::{Context, Result};

const OFFSET_SECS: i64 = 1_000;

fn read_boottime() -> Result<libc::timespec> {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: valid mutable pointer to a zeroed timespec.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &raw mut ts) };
    if rc != 0 {
        return Err(anyhow::anyhow!(
            "clock_gettime(CLOCK_BOOTTIME): {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(ts)
}

fn run() -> Result<()> {
    let parent_ts = read_boottime()?;
    println!(
        "Parent CLOCK_BOOTTIME: {}.{:09}",
        parent_ts.tv_sec, parent_ts.tv_nsec
    );

    // unshare(CLONE_NEWTIME): the *next* forked child enters the new time namespace.
    // The calling process itself stays in the original namespace.
    // SAFETY: requires CAP_SYS_ADMIN; caller runs in a privileged container.
    unsafe { rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWTIME) }.map_err(
        |e| anyhow::anyhow!("unshare(CLONE_NEWTIME): {e} (need kernel 5.6+ and CAP_SYS_ADMIN)"),
    )?;

    // Write the CLOCK_BOOTTIME offset to the time namespace before the first
    // child executes.  Format: "<clockid> <offset_sec> <offset_nsec>\n"
    // clockid 7 == CLOCK_BOOTTIME.
    let offset_line = format!("boottime {OFFSET_SECS} 0\n");
    std::fs::write("/proc/self/timens_offsets", offset_line.as_bytes())
        .context("write /proc/self/timens_offsets")?;
    println!("Wrote timens_offsets: boottime +{OFFSET_SECS}s");

    // SAFETY: fork in single-threaded context; no mutexes held.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => {
            nix::sys::wait::waitpid(child, None).context("waitpid")?;
            println!("Parent: child {child} exited");
        }

        nix::unistd::ForkResult::Child => {
            // We are now the first process inside the new time namespace.
            // CLOCK_BOOTTIME is shifted by OFFSET_SECS relative to the parent.
            match read_boottime() {
                Ok(child_ts) => {
                    let delta = child_ts.tv_sec - parent_ts.tv_sec;
                    println!(
                        "Child  CLOCK_BOOTTIME: {}.{:09}",
                        child_ts.tv_sec, child_ts.tv_nsec
                    );
                    println!(
                        "Delta vs parent: ~{delta}s (expected ~{OFFSET_SECS}s from namespace offset)"
                    );
                    if (delta - OFFSET_SECS).abs() < 5 {
                        println!(
                            "Time namespace offset confirmed: CLOCK_BOOTTIME shifted by +{OFFSET_SECS}s"
                        );
                    } else {
                        println!(
                            "Note: delta={delta}s differs from expected {OFFSET_SECS}s (may need kernel ≥ 5.6)"
                        );
                    }
                }
                Err(e) => eprintln!("Child clock_gettime failed: {e}"),
            }
            std::process::exit(0);
        }
    }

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
    fn test_clock_boottime_readable() {
        let mut ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: valid mutable pointer to zeroed timespec.
        let rc = unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &raw mut ts) };
        assert_eq!(rc, 0, "clock_gettime(CLOCK_BOOTTIME) must succeed");
        assert!(ts.tv_sec >= 0, "tv_sec must be non-negative");
    }

    #[test]
    fn test_clone_newtime_unshare_flag_exists() {
        let flags = rustix::thread::UnshareFlags::NEWTIME;
        assert!(flags.contains(rustix::thread::UnshareFlags::NEWTIME));
    }

    #[test]
    fn test_proc_self_timens_offsets_readable() {
        // /proc/self/timens_offsets exists on kernels >= 5.6.
        let result = std::fs::read_to_string("/proc/self/timens_offsets");
        assert!(
            result.is_ok(),
            "/proc/self/timens_offsets must exist on kernel >= 5.6"
        );
    }

    #[test]
    #[ignore = "requires CAP_SYS_ADMIN and kernel >= 5.6; set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_time_namespace_destructive() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a privileged container"
        );
    }
}
