//! Sockets — Linux abstract-namespace Unix sockets (`us_abstract_bind`, TLPI §57.6).
//!
//! Linux extends Unix-domain sockets with an "abstract namespace": names that
//! begin with a NUL byte (`\0`) exist only in kernel memory, not on the
//! filesystem.  Benefits:
//! - No cleanup needed: the kernel removes the name when all fds are closed.
//! - No permission issues: any process can bind or connect (subject to normal
//!   socket peer permission rules, not file permissions).
//! - Avoids stale socket files after a crash.
//!
//! The `\0` prefix means the name never appears in `ls /tmp` or similar.
//! This is a Linux-only extension not available on macOS/BSDs.
//!
//! Key syscall: `bind(2)` with `sun_path[0] == '\0'`.
//!
//! Usage: `us_abstract_bind`
use anyhow::{Context, Result};
use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};

const ABSTRACT_NAME: &[u8] = b"\0rust_tlpi_abstract";

fn main() -> Result<()> {
    let fd =
        rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None).context("socket")?;

    let addr = SocketAddrUnix::new_abstract_name(&ABSTRACT_NAME[1..]).context("abstract addr")?;
    rustix::net::bind(&fd, &addr).context("bind")?;
    rustix::net::listen(&fd, 5).context("listen")?;

    println!(
        "Bound abstract socket {:?} (no filesystem entry)",
        String::from_utf8_lossy(ABSTRACT_NAME)
    );

    // Verify by connecting from another socket.
    let client = rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None)
        .context("client socket")?;
    rustix::net::connect(&client, &addr).context("connect")?;
    let _accepted = rustix::net::accept(&fd).context("accept")?;

    println!("Connection accepted via abstract socket — no /tmp file created");
    Ok(())
}
