//! TLPI §10.1 — `clock_gettime(2)`: read `CLOCK_REALTIME` and `CLOCK_MONOTONIC`.
//!
//! Linux provides multiple independent clock sources accessible via `clock_gettime(2)`:
//! - `CLOCK_REALTIME`: wall-clock time (seconds since Unix epoch, 1970-01-01 UTC).
//!   Can jump backward or forward if the system clock is adjusted (e.g. by NTP).
//! - `CLOCK_MONOTONIC`: a monotonically increasing counter (seconds since some
//!   unspecified boot-relative epoch).  Never goes backward; immune to NTP adjustments.
//!   Ideal for measuring elapsed time intervals.
//!
//! `clock_gettime` returns nanosecond precision; `gettimeofday` (the old API)
//! only provides microseconds and is deprecated.
//!
//! Key syscall: `clock_gettime(2)`. Crate: `rustix::time::clock_gettime`.
use rustix::time::{ClockId, clock_gettime};

fn main() {
    let realtime = clock_gettime(ClockId::Realtime);
    let monotonic = clock_gettime(ClockId::Monotonic);

    // CLOCK_REALTIME measures wall-clock time; may jump due to NTP or manual adjustment.
    println!(
        "CLOCK_REALTIME:  {} sec {} nsec (seconds since Unix epoch)",
        realtime.tv_sec, realtime.tv_nsec
    );
    // CLOCK_MONOTONIC is steady; use it for measuring durations, not absolute time.
    println!(
        "CLOCK_MONOTONIC: {} sec {} nsec (seconds since boot)",
        monotonic.tv_sec, monotonic.tv_nsec
    );
}
