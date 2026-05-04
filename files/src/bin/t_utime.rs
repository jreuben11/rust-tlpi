//! TLPI §15.2 — `utime(2)` / `utimes(2)`: modifying file timestamps.
//!
//! Files have three timestamps: `atime` (last access), `mtime` (last data modification),
//! and `ctime` (last inode/metadata change). Only `atime` and `mtime` can be set
//! explicitly; `ctime` is always updated by the kernel to "now" on any metadata write.
//!
//! The POSIX-standard `utime(2)` accepts second-precision values. The `utimes(2)` call
//! allows microsecond precision. Modern Linux prefers `utimensat(2)` (nanosecond
//! precision), which we use here from `rustix` — it is strictly a superset.
//!
//! Privilege: the file owner (or a process with `CAP_FOWNER`) can set arbitrary
//! timestamps. An unprivileged process that doesn't own the file can only reset both
//! timestamps to "now" (by passing `NULL` / `UTIME_NOW`).
//!
//! Key syscalls: `utimensat(2)` (supersedes `utime`, `utimes`).
//! Usage: `t_utime file atime-secs mtime-secs`
use anyhow::{Context, Result};
use rustix::fs::{AtFlags, CWD, Timestamps, utimensat};
use rustix::time::Timespec;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 4,
        "Usage: {} file atime-secs mtime-secs",
        args[0]
    );

    let path = &args[1];
    let atime_secs: i64 = args[2].parse().context("atime-secs must be an integer")?;
    let mtime_secs: i64 = args[3].parse().context("mtime-secs must be an integer")?;

    // `tv_nsec = 0` requests second-precision, equivalent to the old `utime(2)`.
    // Use `UTIME_NOW` (a special constant) to set a timestamp to the current time,
    // or `UTIME_OMIT` to leave a timestamp unchanged without touching the other.
    let times = Timestamps {
        last_access: Timespec {
            tv_sec: atime_secs,
            tv_nsec: 0,
        },
        last_modification: Timespec {
            tv_sec: mtime_secs,
            tv_nsec: 0,
        },
    };
    // `CWD` + a relative path resolves relative to the current working directory,
    // equivalent to the non-`at` variants. `AtFlags::empty()` follows symlinks.
    utimensat(CWD, path, &times, AtFlags::empty()).with_context(|| format!("utimensat({path})"))?;

    println!("Set atime={atime_secs}, mtime={mtime_secs} on {path:?}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
