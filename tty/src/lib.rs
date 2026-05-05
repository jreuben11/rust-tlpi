//! TLPI §62.3 — Terminal mode helper functions (`ttySetCbreak` / `ttySetRaw`).
//!
//! Provides two functions for switching a terminal between canonical ("cooked")
//! and non-canonical ("cbreak" / "raw") modes using the POSIX `termios` API
//! via `rustix::termios`.
use rustix::fd::AsFd;
use rustix::termios::{
    InputModes, LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr,
};

/// Switch `fd` to cbreak mode (noncanonical, no echo, signals enabled).
///
/// Returns the previous terminal settings so the caller can restore them.
///
/// # Errors
/// Returns an error if `tcgetattr` or `tcsetattr` fails.
pub fn tty_set_cbreak<Fd: AsFd>(fd: Fd) -> std::io::Result<Termios> {
    let mut t = tcgetattr(&fd)?;
    let orig = t.clone();

    t.local_modes &= !(LocalModes::ICANON | LocalModes::ECHO);
    t.local_modes |= LocalModes::ISIG;
    // Disable CR→NL translation so raw byte values are preserved.
    t.input_modes &= !InputModes::ICRNL;
    // Read one character at a time, block until at least one arrives.
    t.special_codes[SpecialCodeIndex::VMIN] = 1;
    t.special_codes[SpecialCodeIndex::VTIME] = 0;

    tcsetattr(&fd, OptionalActions::Flush, &t)?;
    Ok(orig)
}

/// Switch `fd` to raw mode (all input/output processing disabled).
///
/// Returns the previous terminal settings so the caller can restore them.
///
/// # Errors
/// Returns an error if `tcgetattr` or `tcsetattr` fails.
pub fn tty_set_raw<Fd: AsFd>(fd: Fd) -> std::io::Result<Termios> {
    let mut t = tcgetattr(&fd)?;
    let orig = t.clone();

    // make_raw() clears all the standard flags (ICANON, ECHO, ISIG, IEXTEN,
    // BRKINT, ICRNL, INPCK, ISTRIP, IXON, PARMRK, OPOST) and sets
    // VMIN=1, VTIME=0 — exactly what POSIX raw mode requires.
    t.make_raw();

    tcsetattr(&fd, OptionalActions::Flush, &t)?;
    Ok(orig)
}
