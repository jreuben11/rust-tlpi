//! TLPI §49.5 — Read Pressure Stall Information (PSI) from cgroup v2.
//!
//! PSI (Linux 4.20+) provides quantified measurements of resource pressure.
//! Each resource subsystem exposes a `<resource>.pressure` file with `some`
//! and `full` stall metrics averaged over 10s/60s/300s windows:
//!   `some` — at least one task is stalled
//!   `full` — all non-idle tasks are stalled (worst case)
//!
//! This binary reads `memory.pressure`, `cpu.pressure`, and `io.pressure`
//! from a specified cgroup path (or the root cgroup) and formats them for
//! easy reading.
//!
//! Usage: `psi_monitor [cgroup_path]`
use anyhow::Result;

fn read_pressure(cgroup: &std::path::Path, resource: &str) -> Option<String> {
    let path = cgroup.join(format!("{resource}.pressure"));
    std::fs::read_to_string(&path).ok()
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let cgroup = std::path::PathBuf::from(args.get(1).map_or("/sys/fs/cgroup", String::as_str));

    if !cgroup.exists() {
        anyhow::bail!("{}: not found", cgroup.display());
    }

    println!("PSI for cgroup: {}", cgroup.display());

    for resource in &["memory", "cpu", "io"] {
        match read_pressure(&cgroup, resource) {
            Some(content) => {
                println!("\n{resource}.pressure:");
                for line in content.trim().lines() {
                    println!("  {line}");
                }
            }
            None => {
                println!("\n{resource}.pressure: not available");
            }
        }
    }

    // Also show current memory usage if present.
    if let Ok(current) = std::fs::read_to_string(cgroup.join("memory.current")) {
        let bytes: u64 = current.trim().parse().unwrap_or(0);
        println!("\nmemory.current: {} bytes ({} KiB)", bytes, bytes / 1024);
    }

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
    use super::read_pressure;

    #[test]
    fn test_read_pressure_nonexistent_returns_none() {
        let result = read_pressure(std::path::Path::new("/nonexistent/path"), "memory");
        assert!(result.is_none());
    }

    #[test]
    fn test_psi_root_cgroup_memory() {
        // On a PSI-enabled system the root cgroup has memory.pressure.
        let cgroup = std::path::Path::new("/sys/fs/cgroup");
        if cgroup.exists() {
            // Just check we can call it without panicking; file may or may not exist.
            let _ = read_pressure(cgroup, "memory");
        }
    }
}
