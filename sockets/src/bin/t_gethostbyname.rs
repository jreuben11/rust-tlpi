//! Sockets — `getaddrinfo(3)` hostname-to-address lookup (replaces `gethostbyname`).
//!
//! Resolves a hostname and prints all returned IP addresses along with the
//! canonical name when available, mirroring TLPI `t_gethostbyname.c`.
//!
//! Usage: `t_gethostbyname hostname`
use std::ffi::CString;
use std::net::{Ipv4Addr, Ipv6Addr};

use anyhow::{Context, Result, bail};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} hostname", args[0]);
    }
    let host_c = CString::new(args[1].as_str()).context("host CString")?;

    // SAFETY: zeroed addrinfo is a valid initial state for all C struct fields.
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    hints.ai_family = libc::AF_UNSPEC;
    hints.ai_flags = libc::AI_CANONNAME;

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
        // SAFETY: gai_strerror is valid for any non-zero gai error code.
        let msg = unsafe { std::ffi::CStr::from_ptr(libc::gai_strerror(rc)) };
        bail!("getaddrinfo: {}", msg.to_string_lossy());
    }

    // SAFETY: res is non-null after getaddrinfo succeeded.
    let first = unsafe { &*res };
    if !first.ai_canonname.is_null() {
        // SAFETY: ai_canonname is a valid NUL-terminated C string from getaddrinfo.
        let canon = unsafe { std::ffi::CStr::from_ptr(first.ai_canonname) };
        println!("Canonical name: {}", canon.to_string_lossy());
    }
    println!("Addresses:");

    let mut ai = res;
    while !ai.is_null() {
        // SAFETY: ai is a valid addrinfo pointer.
        let a = unsafe { &*ai };
        let family = i32::from(unsafe { (*a.ai_addr).sa_family });

        if family == libc::AF_INET {
            // SAFETY: ai_addr points to a sockaddr_in (sa_family == AF_INET).
            let sin = unsafe { &*(a.ai_addr.cast::<libc::sockaddr_in>()) };
            let ip = Ipv4Addr::from(sin.sin_addr.s_addr.to_ne_bytes());
            println!("  {ip}  (IPv4)");
        } else if family == libc::AF_INET6 {
            // SAFETY: ai_addr points to a sockaddr_in6 (sa_family == AF_INET6).
            let sin6 = unsafe { &*(a.ai_addr.cast::<libc::sockaddr_in6>()) };
            let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
            println!("  {ip}  (IPv6)");
        }

        ai = a.ai_next;
    }

    // SAFETY: res was returned by getaddrinfo and must be freed exactly once.
    unsafe { libc::freeaddrinfo(res) };
    Ok(())
}
