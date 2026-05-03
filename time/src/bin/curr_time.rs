/// TLPI §10.1 — `clock_gettime(CLOCK_REALTIME)` current time.
///
/// Demonstrates reading `CLOCK_REALTIME` and `CLOCK_MONOTONIC` via rustix.
use rustix::time::{ClockId, clock_gettime};

fn main() {
    let realtime = clock_gettime(ClockId::Realtime);
    let monotonic = clock_gettime(ClockId::Monotonic);

    println!(
        "CLOCK_REALTIME:  {} sec {} nsec (seconds since Unix epoch)",
        realtime.tv_sec, realtime.tv_nsec
    );
    println!(
        "CLOCK_MONOTONIC: {} sec {} nsec (seconds since boot)",
        monotonic.tv_sec, monotonic.tv_nsec
    );
}
