//! Sockets — inetd-style TCP echo server (`is_echo_inetd_sv`, TLPI §60.x).
//!
//! The `inetd`/`xinetd` super-server model: inetd listens on the port, accepts
//! a connection, forks a child, and replaces the child's stdin/stdout/stderr
//! with the connected socket fd using `dup2(2)`.  The child then just reads
//! from stdin and writes to stdout — it never calls `accept` or knows its
//! own port.  This keeps the per-service code simple.
//!
//! This binary implements that pattern: it assumes fd 0 (stdin) is already
//! connected and uses `rustix::stdio::stdin()` / `stdout()` directly.
//!
//! Key concept: `dup2(2)` in the parent/inetd copies a socket fd over fd 0
//! before exec, making the service unaware of sockets entirely.
//!
//! Usage: `is_echo_inetd_sv`  (no arguments; inetd wires up stdin/stdout)
use anyhow::Result;
use sockets::{Error, read_line, writen};

fn main() -> Result<()> {
    let stdin = rustix::stdio::stdin();
    let stdout = rustix::stdio::stdout();

    loop {
        let line = match read_line(stdin) {
            Ok(l) => l,
            Err(Error::ConnectionClosed) => break,
            Err(e) => return Err(e.into()),
        };
        writen(stdout, line.as_bytes())?;
    }
    Ok(())
}
