//! Sockets — `getservbyname(3)` service-to-port lookup (TLPI §59.9).
//!
//! `getservbyname(3)` reads `/etc/services` (or NSS equivalents) to convert a
//! well-known service name (e.g. "http", "ssh", "smtp") to a port number.
//! This is the legacy API; the modern alternative is `getaddrinfo` with a
//! service-name string as the second argument.
//!
//! Note: `getservbyname` is not thread-safe (it returns a pointer to a static
//! buffer that may be overwritten by subsequent calls or other threads).
//! For new code use `getaddrinfo(3)` which is thread-safe and handles both
//! address and service resolution in one call.
//!
//! Key function: `getservbyname(3)`.
//!
//! Usage: `t_getservbyname service-name [protocol]`
//! The default protocol is "tcp".
use std::ffi::CString;

use anyhow::{Context, Result, bail};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!("Usage: {} service-name [protocol]", args[0]);
    }
    let service = &args[1];
    let proto = args.get(2).map_or("tcp", String::as_str);

    let svc_c = CString::new(service.as_str()).context("service CString")?;
    let proto_c = CString::new(proto).context("protocol CString")?;

    // SAFETY: svc_c and proto_c are valid NUL-terminated C strings for the call duration.
    // getservbyname is not reentrant but safe in a single-threaded program.
    let sp = unsafe { libc::getservbyname(svc_c.as_ptr(), proto_c.as_ptr()) };
    if sp.is_null() {
        bail!("getservbyname: service '{service}' (proto '{proto}') not found");
    }

    // SAFETY: sp is a valid non-null servent pointer returned by getservbyname.
    // s_port is a valid port number in network byte order; upper bits are zero.
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    let port = u16::from_be(unsafe { (*sp).s_port } as u16);

    println!("{service}/{proto}: port {port}");
    Ok(())
}
