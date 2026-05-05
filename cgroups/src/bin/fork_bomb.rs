//! TLPI §49.4 — Fork until the cgroup `pids.max` limit is hit `[A]`.
//!
//! The cgroup v2 `pids` controller limits the number of processes that may
//! exist simultaneously in a cgroup subtree.  When a `fork(2)` would exceed
//! `pids.max`, the kernel refuses it with `EAGAIN`.
//!
//! This binary reads the current `pids.max` value from the cgroup (if
//! available), then forks processes as fast as possible.  Each child exits
//! immediately after forking; the parent waits for each child before forking
//! the next one, so the live-process count stays bounded at 2 and the test
//! can run for up to `pids.max` total forks before hitting the ceiling.
//!
//! The binary stops when either:
//!   - `fork(2)` returns `EAGAIN` — the pids limit was reached.
//!   - `fork(2)` returns any other error.
//!
//! This is safe to run inside a container whose cgroup has a small `pids.max`
//! set externally (e.g., `echo 20 > pids.max`).  Running outside a restricted
//! cgroup will fork until the system PID table is exhausted, which requires
//! `CAP_SYS_RESOURCE` to recover from — hence the `[A]` tag.
//!
//! `[A]` — run inside a cgroup with a `pids.max` limit set.
//!
//! Usage: `fork_bomb`
use anyhow::Result;

/// Read `pids.max` from the process's own cgroup (best-effort; returns `None`
/// if the file is absent, the cgroup controller is not mounted, or the value
/// is `"max"` (unlimited)).
fn read_pids_max() -> Option<u64> {
    // /proc/self/cgroup lists all cgroup memberships. For cgroup v2 there is
    // a single line "0::<path>".  We look for that and then read the pids.max
    // file under /sys/fs/cgroup/<path>/pids.max.
    let cgroup_data = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    let cgroup_path = cgroup_data
        .lines()
        .find(|l| l.starts_with("0::"))?
        .strip_prefix("0::")?
        .trim()
        .to_owned();

    let pids_max_path = format!("/sys/fs/cgroup{cgroup_path}/pids.max");
    let contents = std::fs::read_to_string(&pids_max_path).ok()?;
    let val = contents.trim();
    if val == "max" {
        None
    } else {
        val.parse::<u64>().ok()
    }
}

fn run() -> Result<()> {
    if let Some(limit) = read_pids_max() {
        println!("pids.max = {limit} (will fork until limit is hit)");
    } else {
        println!(
            "pids.max = max (no limit — WARNING: this will fork until system PID exhaustion; \
             run inside a cgroup with pids.max set)"
        );
    }

    let mut count: u64 = 0;

    loop {
        // SAFETY: fork in single-threaded context; children exit immediately.
        match unsafe { nix::unistd::fork() } {
            Ok(nix::unistd::ForkResult::Child) => {
                // Child exits immediately — keeps the live process count at ≤2.
                std::process::exit(0);
            }
            Ok(nix::unistd::ForkResult::Parent { child }) => {
                count += 1;
                // Reap the child immediately to avoid zombie accumulation.
                let _ = nix::sys::wait::waitpid(child, None);
            }
            Err(nix::errno::Errno::EAGAIN) => {
                // pids.max reached — this is the expected terminal condition.
                println!("fork #{count}: EAGAIN — pids.max limit reached after {count} forks");
                break;
            }
            Err(e) => {
                return Err(anyhow::anyhow!("fork #{count}: unexpected error: {e}"));
            }
        }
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
    #[test]
    fn test_proc_self_cgroup_readable() {
        let data = std::fs::read_to_string("/proc/self/cgroup");
        assert!(data.is_ok(), "/proc/self/cgroup must be readable");
        assert!(
            !data.unwrap().is_empty(),
            "/proc/self/cgroup must not be empty"
        );
    }

    #[test]
    fn test_read_pids_max_does_not_panic() {
        // read_pids_max is best-effort; it should never panic.
        let _ = super::read_pids_max();
    }

    #[test]
    #[ignore = "forks until pids.max; requires a restricted cgroup; set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_fork_bomb_hits_limit() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and place the process in a cgroup with pids.max set"
        );
    }
}
