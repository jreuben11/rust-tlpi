//! TLPI §62.3 — `ttySetCbreak` / `ttySetRaw` helper wrappers (`tty_functions`).
//!
//! This binary demonstrates the `tty_set_cbreak()` and `tty_set_raw()` helpers
//! exposed by the `tty` crate library.  Run `test_tty_functions` for an
//! interactive demonstration; this binary just describes the API.
//!
//! Usage: `tty_functions`
fn main() {
    println!("tty helper library — see test_tty_functions for interactive demo.");
    println!("API:");
    println!("  tty::tty_set_cbreak(fd) -> Result<Termios>  — cbreak mode");
    println!("  tty::tty_set_raw(fd)    -> Result<Termios>  — raw mode");
}
