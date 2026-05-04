//! Current-time helper — mirrors TLPI's `curr_time()` from `lib/curr_time.c`.
//!
//! Provides a single function `curr_time()` that returns the current local time
//! as a `"HH:MM:SS"` string.  Used in many TLPI examples that prefix log
//! messages with a timestamp for correlation across concurrent processes.
//!
//! The implementation uses `clock_gettime(CLOCK_REALTIME)` for the high-resolution
//! clock and `localtime_r(3)` for timezone-aware broken-down time conversion.
//! There is no pure-Rust API for timezone conversion in `std` or `rustix`,
//! so the libc bridge is necessary here.
use rustix::time::{ClockId, clock_gettime};

/// Return the current local time as `"HH:MM:SS"`.
///
/// Uses rustix for the clock read and libc `localtime_r` for timezone-local conversion —
/// there is no equivalent in rustix, nix, or std for timezone-aware formatting without
/// an external crate.  Returns `None` if `localtime_r` fails.
#[must_use]
pub fn curr_time() -> Option<String> {
    let ts = clock_gettime(ClockId::Realtime);
    let t: libc::time_t = ts.tv_sec; // Secs = i64 == libc::time_t on Linux x86-64

    // SAFETY: t is a valid Unix timestamp; localtime_r writes into tm which is
    // zero-initialised and exclusively owned here.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&raw const t, &raw mut tm).is_null() {
            return None;
        }
        tm
    };

    Some(format!(
        "{:02}:{:02}:{:02}",
        tm.tm_hour, tm.tm_min, tm.tm_sec
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_curr_time_returns_hms() {
        let t = curr_time().expect("curr_time should succeed");
        // Expect "HH:MM:SS" — two digits, colon, two digits, colon, two digits.
        assert_eq!(t.len(), 8, "expected HH:MM:SS format, got {t:?}");
        assert_eq!(&t[2..3], ":");
        assert_eq!(&t[5..6], ":");
        let _hour: u32 = t[0..2].parse().expect("hour should be numeric");
        let _min: u32 = t[3..5].parse().expect("minute should be numeric");
        let _sec: u32 = t[6..8].parse().expect("second should be numeric");
    }
}
