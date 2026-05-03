/// TLPI §15.2 — utime(2) / utimes(2): modify file timestamps.
///
/// Usage: `t_utime` file atime-secs mtime-secs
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
