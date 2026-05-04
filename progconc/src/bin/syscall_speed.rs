//! TLPI §3 supplementary — measure syscall round-trip latency.
//!
//! This benchmark quantifies the overhead of a minimal Linux syscall.
//! `getppid(2)` is chosen because it does almost no kernel work — it just reads
//! a field from the task struct — making it an ideal proxy for the raw
//! syscall-entry/exit cost (mode switch, argument marshalling, return).
//!
//! Key concept: every syscall crosses the user→kernel boundary via a `syscall`
//! instruction (x86-64), which incurs a privilege-level switch and potential
//! Spectre mitigations (IBRS/STIBP/SSBD).  Dividing total wall time by the
//! call count gives the amortised per-syscall cost, typically 80–300 ns.
//!
//! Usage: `time syscall_speed [num-calls]`
//!
//! Calls `getppid()` the specified number of times (default 10,000,000).
//! Run under `time(1)` to measure elapsed wall time.
use rustix::process::getppid;

fn main() {
    let num_calls: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000_000);

    println!("Calling getppid()");
    // getppid() is the lightest syscall available: no side effects, always succeeds.
    // The loop prevents the compiler from hoisting the call out (result is used via `_`).
    for _ in 0..num_calls {
        let _ = getppid();
    }
}
