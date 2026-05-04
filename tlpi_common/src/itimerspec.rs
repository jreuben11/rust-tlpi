//! TLPI timer-spec string parser — mirrors `itimerspecFromStr` from TLPI's `lib/`.
//!
//! POSIX interval timers (`timer_settime(2)`, `timerfd_settime(2)`) use an
//! `itimerspec` struct with two `timespec` fields:
//! - `it_value`: time until first expiry (0 = disarmed).
//! - `it_interval`: repeat interval after first expiry (0 = one-shot).
//!
//! This module parses the compact textual format used in TLPI CLI programs:
//! `"value_sec[/value_nsec][:interval_sec[/interval_nsec]]"`
//!
//! Examples: `"5"` = one-shot 5s, `"2/500000000:1"` = 2.5s first, repeat 1s.
use rustix::time::{Itimerspec, Timespec};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ItimerspecError {
    #[error("invalid number in itimerspec component: {0:?}")]
    InvalidNumber(String),
}

/// Parse `"value.sec[/value.nsec][:interval.sec[/interval.nsec]]"` into an `Itimerspec`.
///
/// Omitted components default to zero. Mirrors the behaviour of TLPI's `itimerspecFromStr(3)`.
///
/// # Errors
///
/// Returns [`ItimerspecError::InvalidNumber`] if any numeric component cannot be parsed as `i64`.
pub fn itimerspec_from_str(s: &str) -> Result<Itimerspec, ItimerspecError> {
    let (value_part, interval_part) = match s.split_once(':') {
        Some((v, i)) => (v, Some(i)),
        None => (s, None),
    };

    let it_value = make_timespec(value_part)?;
    let it_interval = match interval_part {
        Some(ip) => make_timespec(ip)?,
        None => Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        },
    };

    Ok(Itimerspec {
        it_value,
        it_interval,
    })
}

fn make_timespec(s: &str) -> Result<Timespec, ItimerspecError> {
    if let Some((sec_str, nsec_str)) = s.split_once('/') {
        let sec = sec_str
            .parse::<i64>()
            .map_err(|_| ItimerspecError::InvalidNumber(sec_str.to_owned()))?;
        let nsec = nsec_str
            .parse::<i64>()
            .map_err(|_| ItimerspecError::InvalidNumber(nsec_str.to_owned()))?;
        Ok(Timespec {
            tv_sec: sec,
            tv_nsec: nsec,
        })
    } else {
        let sec = s
            .parse::<i64>()
            .map_err(|_| ItimerspecError::InvalidNumber(s.to_owned()))?;
        Ok(Timespec {
            tv_sec: sec,
            tv_nsec: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn ts(sec: i64, nsec: i64) -> Timespec {
        Timespec {
            tv_sec: sec,
            tv_nsec: nsec,
        }
    }

    #[rstest]
    #[case("5", ts(5, 0), ts(0, 0))]
    #[case("5/500000000", ts(5, 500_000_000), ts(0, 0))]
    #[case("5:1", ts(5, 0), ts(1, 0))]
    #[case("2/100000000:1/200000000", ts(2, 100_000_000), ts(1, 200_000_000))]
    fn test_itimerspec_from_str_ok(
        #[case] input: &str,
        #[case] value: Timespec,
        #[case] interval: Timespec,
    ) {
        let its = itimerspec_from_str(input).expect("should parse");
        assert_eq!(its.it_value.tv_sec, value.tv_sec);
        assert_eq!(its.it_value.tv_nsec, value.tv_nsec);
        assert_eq!(its.it_interval.tv_sec, interval.tv_sec);
        assert_eq!(its.it_interval.tv_nsec, interval.tv_nsec);
    }

    #[test]
    fn test_itimerspec_from_str_bad_input() {
        assert!(matches!(
            itimerspec_from_str("abc"),
            Err(ItimerspecError::InvalidNumber(_))
        ));
    }
}
