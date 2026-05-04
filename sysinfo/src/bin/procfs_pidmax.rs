//! TLPI §11.2 — Read `/proc/sys/kernel/pid_max` via the Linux `/proc` filesystem.
//!
//! `/proc/sys` is a writeable pseudo-filesystem that exposes kernel tunable
//! parameters as plain text files.  Reading `pid_max` shows the maximum PID
//! value the kernel will assign; writing it (as root) changes the limit.
//!
//! On 64-bit Linux the default is 32768 (2^15); it can be raised to 2^22
//! (about 4 million) to support more concurrent processes.  PIDs wrap around
//! after reaching the maximum, starting again from PID 300.
//!
//! Key concept: `/proc` is a kernel interface, not a real filesystem —
//! reads trigger kernel code that formats the value on the fly.
use anyhow::{Context, Result};

fn run() -> Result<()> {
    // The kernel formats this file as a decimal integer followed by a newline.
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
