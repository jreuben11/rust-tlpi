//! TLPI §63.7 — Measure seccomp filter overhead per syscall `[A]`.
//!
//! Seccomp filters are evaluated on every syscall.  Even an `ALLOW`-only default
//! with a single inert rule adds latency because the BPF program runs in the
//! kernel on every entry.  This binary measures that overhead by:
//!
//!   1. Measuring `N` calls to `getppid(2)` *before* loading any filter
//!      (baseline — raw syscall cost).
//!   2. Building a non-trivial filter (one inert deny rule for a synthetic
//!      condition that never matches, plus `ALLOW` default) to ensure the
//!      BPF JIT compiles a multi-instruction program.
//!   3. Loading the filter and measuring another `N` calls to `getppid(2)`.
//!   4. Reporting baseline ns/call, filtered ns/call, and overhead ns/call.
//!
//! `getppid(2)` is used because glibc does NOT cache it (unlike `getpid`),
//! so every call reaches the kernel and is intercepted by seccomp.
//!
//! Note: criterion/cargo-bench cannot be used here — seccomp filters are
//! irreversible once loaded.  The baseline MUST be measured in the same
//! process before loading the filter.
//!
//! `[A]` — loads a seccomp filter permanently restricting the process.
//!
//! Usage: `seccomp_perf [N]`  (default N = `500_000`)
use std::time::Instant;

use anyhow::{Context, Result};
use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

const DEFAULT_N: u64 = 500_000;

/// Call `getppid(2)` n times and return elapsed nanoseconds.
/// Uses a direct libc call so glibc caching does not skip the syscall.
fn bench_getppid(n: u64) -> u64 {
    let start = Instant::now();
    for _ in 0..n {
        // SAFETY: getppid is a pure query syscall with no side effects.
        let _ = unsafe { libc::getppid() };
    }
    u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

fn run() -> Result<()> {
    let n: u64 = std::env::args()
        .nth(1)
        .map_or(DEFAULT_N, |s| s.parse::<u64>().unwrap_or(DEFAULT_N));

    println!("Iterations: {n}");

    // ── Step 1: baseline (no filter) ────────────────────────────────────────
    let baseline_ns = bench_getppid(n);
    let baseline_per = baseline_ns / n.max(1);
    println!("Baseline:   {baseline_ns} ns total  ({baseline_per} ns/call)");

    // ── Step 2: build and load a non-trivial filter ──────────────────────────
    // Default action: Allow.  Add one inert deny rule for `kill(pid=0, sig=0)`
    // — a condition that never fires in our benchmark but forces a multi-step
    // BPF program so the JIT produces non-trivial code.
    let mut filter =
        ScmpFilterContext::new_filter(ScmpAction::Allow).context("create seccomp filter")?;

    // Block kill(0, 0) — inert because we never call it in the benchmark.
    let kill_sc = ScmpSyscall::from_name("kill").context("lookup kill syscall")?;
    filter
        .add_rule_conditional(
            ScmpAction::Errno(libc::EPERM),
            kill_sc,
            &[libseccomp::scmp_cmp!($arg0 == 0)],
        )
        .context("add inert kill rule")?;

    filter.load().context("load seccomp filter")?;
    println!("Filter loaded (inert kill(0,*) → EPERM rule; default ALLOW)");

    // ── Step 3: filtered benchmark ───────────────────────────────────────────
    let filtered_ns = bench_getppid(n);
    let filtered_per = filtered_ns / n.max(1);
    println!("Filtered:   {filtered_ns} ns total  ({filtered_per} ns/call)");

    // ── Step 4: report overhead ──────────────────────────────────────────────
    let overhead_ns = filtered_ns.saturating_sub(baseline_ns);
    let overhead_per = overhead_ns / n.max(1);
    println!("Overhead:   {overhead_ns} ns total  ({overhead_per} ns/call)");

    if filtered_per >= baseline_per {
        let pct = (overhead_per * 100).checked_div(baseline_per).unwrap_or(0);
        println!("Seccomp adds ~{pct}% overhead to getppid syscall latency");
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
    use super::bench_getppid;

    #[test]
    fn test_bench_getppid_returns_positive_ns_for_small_n() {
        let ns = bench_getppid(10);
        assert!(ns > 0, "timing must be positive for 10 calls");
    }

    #[test]
    fn test_overhead_arithmetic_saturating() {
        // Verify saturating_sub doesn't panic when filtered < baseline (warm cache etc.)
        let baseline: u64 = 100;
        let filtered: u64 = 80;
        let overhead = filtered.saturating_sub(baseline);
        assert_eq!(overhead, 0);
    }

    #[test]
    fn test_n_parse_fallback() {
        use super::DEFAULT_N;
        // Simulate parsing bad input → falls back to default
        let parsed: u64 = "bad".parse::<u64>().unwrap_or(DEFAULT_N);
        assert_eq!(parsed, DEFAULT_N);
    }

    #[test]
    #[ignore = "loads a seccomp filter permanently; run inside a container — set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_seccomp_perf_full_run() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a container"
        );
    }
}
