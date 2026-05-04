//! TLPI §15.2 — `utimensat(2)`: nanosecond-precision file timestamp modification.
//!
//! `utimensat(2)` is the most capable timestamp-setting syscall on Linux:
//!   - Nanosecond precision (vs. microseconds for `utimes`, seconds for `utime`).
//!   - Can set atime/mtime independently using `UTIME_OMIT` for each field.
//!   - Can set either or both to "now" without a `gettimeofday` call via `UTIME_NOW`.
//!   - Works on symlink targets (`AT_SYMLINK_NOFOLLOW` to work on the link itself).
//!   - Can operate relative to a directory fd via the first argument.
//!
//! This program exercises the full interface by accepting explicit nanosecond values
//! for both atime and mtime, demonstrating that the kernel stores sub-second precision
//! (verified with `stat --format="%x %y"` or `ls --full-time`).
//!
//! Key syscalls: `utimensat(2)`.
//! Usage: `t_utimes file atime-sec atime-nsec mtime-sec mtime-nsec`
use anyhow::{Context, Result};
use rustix::fs::{AtFlags, CWD, Timestamps, utimensat};
use rustix::time::Timespec;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 6,
        "Usage: {} file atime-sec atime-nsec mtime-sec mtime-nsec",
        args[0]
    );

    let path = &args[1];
    let parse_int = |s: &str, name: &str| -> Result<i64> {
        s.parse()
            .with_context(|| format!("{name} must be an integer"))
    };

    let times = Timestamps {
        last_access: Timespec {
            tv_sec: parse_int(&args[2], "atime-sec")?,
            // `tv_nsec` must be in [0, 999_999_999] for a real timestamp, or the
            // special values `UTIME_NOW`/`UTIME_OMIT` (1e9+1 / 1e9+2 respectively).
            tv_nsec: parse_int(&args[3], "atime-nsec")?,
        },
        last_modification: Timespec {
            tv_sec: parse_int(&args[4], "mtime-sec")?,
            tv_nsec: parse_int(&args[5], "mtime-nsec")?,
        },
    };

    // `AtFlags::empty()` causes the path to be resolved as a normal symlink follow;
    // use `AT_SYMLINK_NOFOLLOW` to set timestamps on the symlink inode itself.
    utimensat(CWD, path, &times, AtFlags::empty()).with_context(|| format!("utimensat({path})"))?;

    println!("Set timestamps on {path:?}");
    println!(
        "  atime = {}.{:09}",
        times.last_access.tv_sec, times.last_access.tv_nsec
    );
    println!(
        "  mtime = {}.{:09}",
        times.last_modification.tv_sec, times.last_modification.tv_nsec
    );

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
