/// TLPI §11.2 — Read `/proc/sys/kernel/pid_max` via `std::fs`.
use anyhow::{Context, Result};

fn run() -> Result<()> {
    let raw = std::fs::read_to_string("/proc/sys/kernel/pid_max")
        .context("reading /proc/sys/kernel/pid_max")?;
    let pid_max: u64 = raw.trim().parse().context("parsing pid_max")?;
    println!("pid_max = {pid_max}");
    Ok(())
}

fn main() -> anyhow::Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_procfs_pidmax_is_positive() {
        let raw = std::fs::read_to_string("/proc/sys/kernel/pid_max").unwrap();
        let pid_max: u64 = raw.trim().parse().unwrap();
        assert!(pid_max > 0);
    }
}
