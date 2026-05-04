//! Shared utilities for all TLPI Rust example programs.
//!
//! This crate mirrors the functionality of TLPI's `lib/` directory (`tlpi_hdr.h`,
//! `error_functions.c`, `get_num.c`, etc.) but in idiomatic Rust with proper error
//! types instead of C's `fprintf(stderr, ...) + exit()` pattern.
//!
//! Modules:
//! - [`daemon`]: double-fork daemonisation (`become_daemon` function).
//! - [`ename`]: symbolic errno name lookup (e.g. `EINVAL` → `"EINVAL"`).
//! - [`error`]: fatal error printing helpers (`usage_err`, `fatal`, etc.).
//! - [`itimerspec`]: parse `"value[:interval]"` strings into `Itimerspec`.
//! - [`parse`]: `get_long` / `get_int` CLI argument parsing with validation.
//! - [`time`]: `curr_time()` for `HH:MM:SS` local time strings.
pub mod daemon;
pub mod ename;
pub mod error;
pub mod itimerspec;
pub mod parse;
pub mod time;
