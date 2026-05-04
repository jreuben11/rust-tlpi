//! Sockets — enumerate all IPv4 and IPv6 addresses for a hostname (TLPI §59.8).
//!
//! `getaddrinfo(3)` is the modern, thread-safe, protocol-independent replacement
//! for the deprecated `gethostbyname(3)`.  With `AI_UNSPEC` it returns both A
//! (IPv4) and AAAA (IPv6) records in RFC 6724 preference order (IPv6 first on
//! dual-stack hosts).
//!
//! This binary iterates the linked list of `addrinfo` results and prints the
//! human-readable address for each entry, showing that a hostname may resolve
//! to multiple addresses (DNS round-robin, multi-homed hosts, etc.).
//!
//! Key function: `getaddrinfo(3)` / `freeaddrinfo(3)`.
//!
//! Usage: `list_host_addresses hostname`
use std::ffi::CString;
use std::net::{Ipv4Addr, Ipv6Addr};

use anyhow::{Context, Result, bail};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} hostname", args[0]);
    }
    let host_c = CString::new(args[1].as_str()).context("host CString")?;

    // SAFETY: zeroed addrinfo is a valid initial state.
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    hints.ai_family = libc::AF_UNSPEC;

    let mut res: *mut libc::addrinfo = std::ptr::null_mut();
    // SAFETY: host_c and hints are valid for the duration of the call.
    let rc = unsafe {
        libc::getaddrinfo(
            host_c.as_ptr(),
            std::ptr::null(),
            &raw const hints,
            &raw mut res,
        )
    };
    if rc != 0 {
        // SAFETY: gai_strerror returns a valid string for any non-zero return code.
        let msg = unsafe { std::ffi::CStr::from_ptr(libc::gai_strerror(rc)) };
        bail!("getaddrinfo: {}", msg.to_string_lossy());
    }

    let mut ai = res;
    while !ai.is_null() {
        // SAFETY: ai is a valid addrinfo pointer from getaddrinfo.
        let a = unsafe { &*ai };
        let family = i32::from(unsafe { (*a.ai_addr).sa_family });

        if family == libc::AF_INET {
            // SAFETY: ai_addr points to a sockaddr_in (confirmed by sa_family == AF_INET).
            let sin = unsafe { &*(a.ai_addr.cast::<libc::sockaddr_in>()) };
            let ip = Ipv4Addr::from(sin.sin_addr.s_addr.to_ne_bytes());
            println!("{ip}");
        } else if family == libc::AF_INET6 {
            // SAFETY: ai_addr points to a sockaddr_in6 (confirmed by sa_family == AF_INET6).
            let sin6 = unsafe { &*(a.ai_addr.cast::<libc::sockaddr_in6>()) };
            let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
            println!("{ip}");
        }

        ai = a.ai_next;
    }

    // SAFETY: res was returned by getaddrinfo and must be freed exactly once.
    unsafe { libc::freeaddrinfo(res) };
    Ok(())
}
