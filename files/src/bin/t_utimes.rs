/// TLPI §15.2 — utimensat(2): nanosecond-precision timestamp modification.
///
/// Usage: `t_utimes` file atime-sec atime-nsec mtime-sec mtime-nsec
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
            tv_nsec: parse_int(&args[3], "atime-nsec")?,
        },
        last_modification: Timespec {
            tv_sec: parse_int(&args[4], "mtime-sec")?,
            tv_nsec: parse_int(&args[5], "mtime-nsec")?,
        },
    };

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
