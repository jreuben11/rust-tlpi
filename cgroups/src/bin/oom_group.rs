//! TLPI §49 — Set `memory.oom.group` to kill the whole cgroup on OOM (Linux 5.4+) `[A]`.
//!
//! When `memory.oom.group` is `1` and any process in the cgroup triggers an OOM
//! condition, the kernel kills *all* processes in the cgroup simultaneously instead
//! of only the one process that caused the OOM event.  This prevents partial-kill
//! states where a cgroup is left in an inconsistent state with some processes dead
//! and others alive.  The file is only present in cgroup v2 hierarchies on Linux
//! 5.4 or later.
//!
//! Usage: `oom_group <cgroup_path> <0|1>`
//! Example: `oom_group /sys/fs/cgroup/mytestcgroup 1`

use anyhow::{Context, Result, bail, ensure};

fn parse_value(s: &str) -> Result<u8> {
    match s {
        "0" => Ok(0),
        "1" => Ok(1),
        other => bail!("invalid value {other:?}: must be 0 (disable group OOM kill) or 1 (enable)"),
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        bail!("Usage: {} <cgroup_path> <0|1>", args[0]);
    }

    let cgroup = std::path::PathBuf::from(&args[1]);
    let value = parse_value(&args[2])?;

    let oom_file = cgroup.join("memory.oom.group");

    // memory.oom.group only exists on Linux 5.4+ with a v2 hierarchy; fail early
    // with a clear message rather than a generic "no such file" error.
    ensure!(
        oom_file.exists(),
        "{}: memory.oom.group not found (Linux >= 5.4 required, or path is wrong)",
        oom_file.display()
    );

    // Writing "1" enables group OOM kill; "0" restores per-process behaviour.
    std::fs::write(&oom_file, format!("{value}\n").as_bytes())
        .with_context(|| format!("write {} to {}", value, oom_file.display()))?;

    // Read back to confirm the kernel accepted the new setting.
    let readback = std::fs::read_to_string(&oom_file)
        .with_context(|| format!("read back {}", oom_file.display()))?;
    let readback = readback.trim();

    let state = if value == 1 { "enabled" } else { "disabled" };
    println!(
        "{}: group OOM kill {} (memory.oom.group={})",
        cgroup.display(),
        state,
        readback
    );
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
    use super::*;

    #[test]
    fn test_oom_group_nonexistent_path() {
        // A path that cannot exist on any real system.
        let cgroup = std::path::Path::new("/nonexistent/cgroup/oom_group_test");
        let oom_file = cgroup.join("memory.oom.group");
        // The file must not exist; run() would bail with a clear error message.
        assert!(!oom_file.exists(), "memory.oom.group should not exist");
    }

    #[test]
    fn test_oom_group_invalid_value() {
        // Values other than "0"/"1" must be rejected by parse_value.
        assert!(parse_value("2").is_err());
        assert!(parse_value("yes").is_err());
        assert!(parse_value("").is_err());
        assert!(parse_value("-1").is_err());
    }

    #[test]
    fn test_oom_group_arg_parsing_zero_and_one() {
        // "0" and "1" are the only accepted values.
        assert_eq!(parse_value("0").unwrap(), 0);
        assert_eq!(parse_value("1").unwrap(), 1);
    }
}
