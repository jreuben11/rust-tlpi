//! TLPI §44.4 — replicate `ls | wc -l` via `std::process::Command`.
//!
//! Spawns `ls` with its stdout piped, then passes that pipe as stdin to `wc -l`.
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

fn main() -> Result<()> {
    let mut ls = Command::new("ls")
        .stdout(Stdio::piped())
        .spawn()
        .context("spawn ls")?;

    let ls_stdout = ls.stdout.take().context("ls stdout")?;

    let wc = Command::new("wc")
        .arg("-l")
        .stdin(ls_stdout)
        .output()
        .context("wc -l")?;

    ls.wait().context("wait ls")?;
    print!("{}", String::from_utf8_lossy(&wc.stdout));
    Ok(())
}
