//! Sockets — `getsockname(2)` / `getpeername(2)` demonstration (TLPI §56.5).
//!
//! After a TCP connection is established, either end can query its local
//! address (`getsockname`) and the remote peer's address (`getpeername`).
//!
//! Why this matters:
//! - A server that bound to port 0 learns its assigned ephemeral port via
//!   `getsockname` after `bind(2)` or `accept(2)`.
//! - After `connect(2)`, a client that didn't explicitly bind can learn which
//!   local IP and port the kernel assigned (for logging or NAT traversal).
//! - Both addresses together uniquely identify a TCP connection (4-tuple).
//!
//! Key syscalls: `getsockname(2)`, `getpeername(2)`.
//!
//! Usage: `socknames`
use std::net::{TcpListener, TcpStream};

use anyhow::{Context, Result};

fn main() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").context("bind")?;
    let port = listener.local_addr().context("local_addr")?.port();

    let client = TcpStream::connect(format!("127.0.0.1:{port}")).context("connect")?;
    let (server, peer) = listener.accept().context("accept")?;

    println!("Server listener bound to:  {}", listener.local_addr()?);
    println!();
    println!("Client socket:");
    println!("  local  (getsockname): {}", client.local_addr()?);
    println!("  remote (getpeername): {}", client.peer_addr()?);
    println!();
    println!("Accepted server socket (peer came from {peer}):");
    println!("  local  (getsockname): {}", server.local_addr()?);
    println!("  remote (getpeername): {}", server.peer_addr()?);

    Ok(())
}
