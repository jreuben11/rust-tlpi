//! Sockets — `getsockname(2)` / `getpeername(2)` demonstration.
//!
//! Creates a TCP connection to loopback and prints the local and remote
//! addresses on both ends of the connection, mirroring TLPI `socknames.c`.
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
