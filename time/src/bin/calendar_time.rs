//! TLPI §10.1 — Calendar time: `clock_gettime`, `gmtime_r`, `localtime_r`, `mktime`.
//!
//! Demonstrates the Linux time representation chain:
//! 1. `clock_gettime(CLOCK_REALTIME)` → seconds since the Unix epoch (1970-01-01 UTC).
//! 2. `gmtime_r(t)` → broken-down UTC time (`struct tm`).
//! 3. `localtime_r(t)` → broken-down local time (timezone-aware via `TZ`/`/etc/localtime`).
//! 4. `strftime(3)` → human-readable string from `struct tm`.
//! 5. `mktime(3)` → round-trip: broken-down local time back to epoch seconds.
//!
//! The `_r` (reentrant) variants are used because the non-reentrant `gmtime`/
//! `localtime` return pointers to a shared static buffer — unsafe in threaded code.
//!
//! Key functions: `clock_gettime(2)`, `gmtime_r(3)`, `localtime_r(3)`, `mktime(3)`, `strftime(3)`.
use rustix::time::{ClockId, clock_gettime};

fn strftime_buf(fmt: &str, tm: &libc::tm) -> String {
    let mut buf = vec![0u8; 256];
    let fmt_c = std::ffi::CString::new(fmt).unwrap_or_default();
    // SAFETY: buf is large enough; fmt_c and tm are valid.
    let n = unsafe {
        libc::strftime(
            buf.as_mut_ptr().cast(),
            buf.len(),
            fmt_c.as_ptr(),
            &raw const *tm,
        )
    };
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

fn main() {
    let ts = clock_gettime(ClockId::Realtime);
    let t: libc::time_t = ts.tv_sec;

    // SAFETY: t is a valid Unix timestamp; we use the reentrant _r variant.
    // gmtime_r converts epoch seconds to UTC broken-down time (ignores timezone).
    let gmt = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&raw const t, &raw mut tm);
        tm
    };
    // localtime_r applies the TZ environment variable / /etc/localtime offset.
    let local = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&raw const t, &raw mut tm);
        tm
    };

    println!("Seconds since epoch: {t}");
    // %Z in strftime expands to the local timezone abbreviation (e.g. "UTC", "EST").
    println!("UTC:   {}", strftime_buf("%Y-%m-%d %H:%M:%S", &gmt));
    println!("Local: {}", strftime_buf("%Y-%m-%d %H:%M:%S %Z", &local));

    // mktime(3) normalises the struct tm fields and converts back to epoch seconds.
    // It also sets tm_wday (day of week) and tm_yday (day of year).
    // SAFETY: local is a valid tm structure.
    let roundtrip = unsafe {
        let mut tm = local;
        libc::mktime(&raw mut tm)
    };
    println!(
        "mktime(localtime) = {roundtrip} (original = {t}, delta = {})",
        roundtrip - t
    );
}
