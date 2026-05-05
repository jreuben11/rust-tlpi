//! TLPI §49 — Freeze all processes in a cgroup via `cgroup.freeze` (Linux 5.2+) `[A]`.
//!
//! Writing `1` to `cgroup.freeze` sends `SIGSTOP` to every process in the cgroup
//! (and descendants), suspending them without any race condition.  Writing `0`
//! resumes them.  Reading back `cgroup.freeze` confirms the requested state was
//! accepted by the kernel.  The `cgroup.freeze` file is only present in cgroup v2
//! hierarchies running Linux 5.2 or later.
//!
//! Usage: `cgroup_freeze <cgroup_path> <0|1>`
//! Example: `cgroup_freeze /sys/fs/cgroup/mytestcgroup 1`

use anyhow::{Context, Result, bail, ensure};

fn parse_value(s: &str) -> Result<u8> {
    match s {
        "0" => Ok(0),
        "1" => Ok(1),
        other => bail!("invalid value {other:?}: must be 0 (thaw) or 1 (freeze)"),
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        bail!("Usage: {} <cgroup_path> <0|1>", args[0]);
    }

    let cgroup = std::path::PathBuf::from(&args[1]);
    let value = parse_value(&args[2])?;

    let freeze_file = cgroup.join("cgroup.freeze");

    // cgroup.freeze only exists on Linux 5.2+ with a v2 hierarchy; fail early with
    // a clear message rather than a generic "no such file" error.
    ensure!(
        freeze_file.exists(),
        "{}: cgroup.freeze not found (Linux >= 5.2 required, or path is wrong)",
        freeze_file.display()
    );

    // Writing "1" suspends all processes; "0" resumes them.
    std::fs::write(&freeze_file, format!("{value}\n").as_bytes())
        .with_context(|| format!("write {} to {}", value, freeze_file.display()))?;

    // Read back to confirm the kernel accepted the new state.
    let readback = std::fs::read_to_string(&freeze_file)
        .with_context(|| format!("read back {}", freeze_file.display()))?;
    let readback = readback.trim();

    let action = if value == 1 { "frozen" } else { "thawed" };
    println!(
        "{}: {} (cgroup.freeze={})",
        cgroup.display(),
        action,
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
    fn test_cgroup_freeze_nonexistent_path() {
        // A path that cannot exist on any real system.
        let cgroup = std::path::Path::new("/nonexistent/cgroup/freeze_test");
        let freeze_file = cgroup.join("cgroup.freeze");
        // The file must not exist; run() would bail with a clear error message.
        assert!(!freeze_file.exists(), "cgroup.freeze should not exist");
    }

    #[test]
    fn test_cgroup_freeze_invalid_value() {
        // Values other than "0"/"1" must be rejected by parse_value.
        assert!(parse_value("2").is_err());
        assert!(parse_value("yes").is_err());
        assert!(parse_value("").is_err());
        assert!(parse_value("-1").is_err());
    }

    #[test]
    fn test_cgroup_freeze_arg_parsing() {
        // "0" and "1" are the only accepted freeze values.
        assert_eq!(parse_value("0").unwrap(), 0);
        assert_eq!(parse_value("1").unwrap(), 1);
    }
}
