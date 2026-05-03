//! TLPI §3 supplementary — measure syscall round-trip latency.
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
    for _ in 0..num_calls {
        let _ = getppid();
    }
}
