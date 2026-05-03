/// TLPI §15.4 — chmod(2), Mode bits, SUID/SGID.
use anyhow::{Context, Result};
use rustix::fs::{Mode, chmod, stat};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 3,
        "Usage: {} file octal-mode",
        args[0]
    );
    let path = &args[1];
    let mode_val = u32::from_str_radix(&args[2], 8)
        .with_context(|| format!("invalid octal mode {:?}", args[2]))?;
    let mode = Mode::from_bits_retain(mode_val);

    let before = stat(path).with_context(|| format!("stat({path})"))?;
    println!("Before: {:04o}", before.st_mode & 0o7777);

    chmod(path, mode).with_context(|| format!("chmod({path}, {mode_val:04o})"))?;

    let after = stat(path).with_context(|| format!("stat({path}) after chmod"))?;
    println!("After:  {:04o}", after.st_mode & 0o7777);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
