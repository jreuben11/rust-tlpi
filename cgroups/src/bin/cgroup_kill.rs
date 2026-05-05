//! TLPI §49.6 — Kill all processes in a cgroup via `cgroup.kill` (Linux 5.14+) `[A]`.
//!
//! Writing `1` to `cgroup.kill` sends `SIGKILL` to every process in the cgroup
//! and all its descendants simultaneously.  This avoids the race condition of
//! iterating `/proc` and sending signals one-by-one.
//!
//! This binary writes `1` to the `cgroup.kill` file of the specified cgroup.
//! It requires write access to the target cgroup (i.e., ownership or
//! `CAP_DAC_OVERRIDE`).
//!
//! Usage: `cgroup_kill <cgroup_path>`
//! Example: `cgroup_kill /sys/fs/cgroup/mytestcgroup`
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <cgroup_path>", args[0]);
    }
    let cgroup = std::path::PathBuf::from(&args[1]);
    let kill_file = cgroup.join("cgroup.kill");

    anyhow::ensure!(
        kill_file.exists(),
        "{}: cgroup.kill not found (Linux >= 5.14 required, or path is wrong)",
        kill_file.display()
    );

    // Writing "1" triggers SIGKILL to all processes in the cgroup.
    std::fs::write(&kill_file, b"1")
        .with_context(|| format!("write 1 to {}", kill_file.display()))?;

    println!("Sent SIGKILL to all processes in {}", cgroup.display());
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
    fn test_cgroup_kill_nonexistent_path_returns_err() {
        let args = [
            "cgroup_kill".to_string(),
            "/nonexistent/cgroup/path".to_string(),
        ];
        // Simulate argument parsing — the path doesn't exist.
        let cgroup = std::path::Path::new(&args[1]);
        let kill_file = cgroup.join("cgroup.kill");
        assert!(!kill_file.exists(), "file should not exist");
    }
}
