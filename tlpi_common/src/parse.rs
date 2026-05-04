//! TLPI CLI argument parsing — mirrors `getLong`/`getInt` from TLPI's `lib/get_num.c`.
//!
//! Many TLPI example programs accept numeric CLI arguments with optional
//! constraints (must be positive, non-negative, hexadecimal, etc.).  Rather
//! than duplicating this logic in every binary, it lives here.
//!
//! Flags mirror the `GN_*` constants from TLPI's `get_num.h`:
//! - `GN_NONNEG`: value must be ≥ 0.
//! - `GN_GT_0`: value must be > 0.
//! - `GN_ANY_BASE`: auto-detect base from prefix (`0x`→hex, `0`→octal).
//! - `GN_BASE_8`: always interpret as octal.
//! - `GN_BASE_16`: always interpret as hexadecimal.
use thiserror::Error;

pub const GN_NONNEG: u32 = 0x01;
pub const GN_GT_0: u32 = 0x02;
pub const GN_ANY_BASE: u32 = 0x04;
pub const GN_BASE_8: u32 = 0x08;
pub const GN_BASE_16: u32 = 0x10;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseNumError {
    #[error("empty string")]
    Empty,
    #[error("non-numeric characters in {0:?}")]
    NonNumeric(String),
    #[error("value {0:?} out of range")]
    OutOfRange(String),
    #[error("negative value not allowed")]
    Negative,
    #[error("value must be > 0")]
    NotPositive,
}

/// Parse a CLI argument string into an `i64` with optional validation.
///
/// # Errors
///
/// Returns [`ParseNumError`] on empty input, non-numeric content, range overflow,
/// or failed `GN_NONNEG`/`GN_GT_0` constraint checks.
///
/// Mirrors the behaviour of TLPI's `getLong(3)`.
pub fn get_long(arg: &str, flags: u32) -> Result<i64, ParseNumError> {
    if arg.is_empty() {
        return Err(ParseNumError::Empty);
    }

    let (radix, strip) = if flags & GN_ANY_BASE != 0 {
        if arg.starts_with("0x") || arg.starts_with("0X") {
            (16u32, 2usize)
        } else if arg.starts_with('0') && arg.len() > 1 {
            (8, 0)
        } else {
            (10, 0)
        }
    } else if flags & GN_BASE_16 != 0 {
        let strip = usize::from(arg.starts_with("0x") || arg.starts_with("0X")) * 2;
        (16, strip)
    } else if flags & GN_BASE_8 != 0 {
        (8, 0)
    } else {
        (10, 0)
    };

    let digits = &arg[strip..];
    let val = i64::from_str_radix(digits, radix).map_err(|e| {
        use std::num::IntErrorKind::{NegOverflow, PosOverflow};
        match e.kind() {
            PosOverflow | NegOverflow => ParseNumError::OutOfRange(arg.to_owned()),
            _ => ParseNumError::NonNumeric(arg.to_owned()),
        }
    })?;

    if flags & GN_NONNEG != 0 && val < 0 {
        return Err(ParseNumError::Negative);
    }
    if flags & GN_GT_0 != 0 && val <= 0 {
        return Err(ParseNumError::NotPositive);
    }

    Ok(val)
}

/// Parse a CLI argument string into an `i32` with optional validation.
///
/// # Errors
///
/// Returns [`ParseNumError`] on the same conditions as [`get_long`], plus if the
/// parsed `i64` value doesn't fit in `i32`.
///
/// Mirrors the behaviour of TLPI's `getInt(3)`.
pub fn get_int(arg: &str, flags: u32) -> Result<i32, ParseNumError> {
    let val = get_long(arg, flags)?;
    i32::try_from(val).map_err(|_| ParseNumError::OutOfRange(arg.to_owned()))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case("42", 0, Ok(42))]
    #[case("-1", 0, Ok(-1))]
    #[case("0xff", GN_ANY_BASE, Ok(255))]
    #[case("0755", GN_ANY_BASE, Ok(0o755))]
    #[case("ff", GN_BASE_16, Ok(255))]
    #[case("0x1A", GN_BASE_16, Ok(26))]
    #[case("", 0, Err(ParseNumError::Empty))]
    #[case("abc", 0, Err(ParseNumError::NonNumeric("abc".into())))]
    #[case("-1", GN_NONNEG, Err(ParseNumError::Negative))]
    #[case("0", GN_GT_0, Err(ParseNumError::NotPositive))]
    fn test_get_long(
        #[case] arg: &str,
        #[case] flags: u32,
        #[case] expected: Result<i64, ParseNumError>,
    ) {
        assert_eq!(get_long(arg, flags), expected);
    }

    #[test]
    fn test_get_int_overflow() {
        let big = format!("{}", i64::from(i32::MAX) + 1);
        assert!(matches!(
            get_int(&big, 0),
            Err(ParseNumError::OutOfRange(_))
        ));
    }

    #[test]
    fn test_get_int_ok() {
        assert_eq!(get_int("100", 0), Ok(100));
    }
}
