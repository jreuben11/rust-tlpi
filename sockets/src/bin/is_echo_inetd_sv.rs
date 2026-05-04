//! Sockets — inetd-style TCP echo server (`is_echo_inetd_sv`, TLPI §60.x).
//!
//! When launched by inetd, stdin/stdout are the connected socket.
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
