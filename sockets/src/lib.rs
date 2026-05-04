//! Helper functions for the `sockets` chapter (TLPI §56–61).
//!
//! Provides portable wrappers around `getaddrinfo(3)`, Unix-domain socket
//! creation, and reliable I/O helpers (`readn`/`writen`/`read_line`).
//!
//! `getaddrinfo(3)` is the modern (protocol-independent) API that replaced the
//! deprecated `gethostbyname(3)` / `getservbyname(3)` pair.  It returns a linked
//! list of `addrinfo` structs covering all address families (`AF_INET`, `AF_INET6`)
//! and socket types matching the requested service.
//!
//! The `readn`/`writen` helpers compensate for the fact that `read(2)` and
//! `write(2)` on sockets may perform *short* reads/writes even without an error —
//! the kernel may return less than requested when buffers are partially full.
//! TCP in particular is a byte stream with no guaranteed record boundaries.
use std::ffi::CString;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::path::Path;

pub use rustix::net::SocketType as SockType;
use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Rustix(#[from] rustix::io::Errno),
    #[error("address resolution failed: {0}")]
    Resolve(String),
    #[error("no usable address for {0}")]
    NoAddress(String),
    #[error("ancillary data missing: {0}")]
    AncillaryMissing(String),
    #[error("connection closed")]
    ConnectionClosed,
    #[error("nul byte in string")]
    Nul(#[from] std::ffi::NulError),
}

pub type Result<T> = std::result::Result<T, Error>;

// RAII wrapper that calls freeaddrinfo on drop.
struct AddrInfoGuard(*mut libc::addrinfo);

impl Drop for AddrInfoGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: self.0 was returned by getaddrinfo and not yet freed.
            unsafe { libc::freeaddrinfo(self.0) };
        }
    }
}

/// Read exactly `n` bytes from `fd`, returning the buffer.
///
/// Loops on short reads because TCP (and Unix stream sockets) can return fewer
/// bytes than requested when the receive buffer is partially filled.  This is
/// not an error — it just means the rest of the data hasn't arrived yet.
///
/// # Errors
///
/// Returns [`Error::ConnectionClosed`] if EOF is reached before `n` bytes.
/// Returns [`Error::Rustix`] on any I/O error.
pub fn readn(fd: BorrowedFd<'_>, n: usize) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; n];
    let mut total = 0;
    while total < n {
        let got = rustix::io::read(fd, &mut buf[total..])?;
        // read(2) returning 0 means the peer closed the connection (EOF).
        if got == 0 {
            return Err(Error::ConnectionClosed);
        }
        total += got;
    }
    Ok(buf)
}

/// Write all of `data` to `fd`, retrying on short writes.
///
/// A single `write(2)` to a socket may write fewer bytes than requested when
/// the send buffer is nearly full.  This wrapper retries until all bytes are
/// sent, which is the correct behaviour for stream (TCP / Unix `SOCK_STREAM`) sockets.
///
/// # Errors
///
/// Returns [`Error::Rustix`] on any I/O error.
pub fn writen(fd: BorrowedFd<'_>, data: &[u8]) -> Result<()> {
    let mut total = 0;
    while total < data.len() {
        let n = rustix::io::write(fd, &data[total..])?;
        total += n;
    }
    Ok(())
}

/// Read from `fd` until `'\n'` (inclusive) or EOF.
///
/// Returns the line as a `String`.  Returns [`Error::ConnectionClosed`] if
/// EOF is reached before any bytes are read.
///
/// # Errors
///
/// Returns [`Error::ConnectionClosed`] on unexpected EOF.
/// Returns [`Error::Rustix`] on any I/O error.
pub fn read_line(fd: BorrowedFd<'_>) -> Result<String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let n = rustix::io::read(fd, &mut byte)?;
        if n == 0 {
            if line.is_empty() {
                return Err(Error::ConnectionClosed);
            }
            break;
        }
        line.push(byte[0]);
        if byte[0] == b'\n' {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

/// Connect to `host:service` using the given socket type (STREAM or DGRAM).
///
/// Iterates `getaddrinfo(3)` results in order, returning the first socket that
/// connects successfully.  `AF_UNSPEC` makes the function work with both IPv4
/// and IPv6 servers; `getaddrinfo` returns whichever address families the host
/// resolves to, ordered by RFC 6724 preference rules.
///
/// For `SOCK_DGRAM`, `connect(2)` does not send any packets — it just sets the
/// default destination so that subsequent `send(2)` calls (without `sendto`) work.
///
/// # Errors
///
/// Returns [`Error::Resolve`] if name resolution fails, [`Error::NoAddress`]
/// if no address could be connected to, or [`Error::Nul`] on invalid strings.
pub fn inet_connect(host: &str, service: &str, sock_type: libc::c_int) -> Result<OwnedFd> {
    let host_c = CString::new(host)?;
    let svc_c = CString::new(service)?;

    // SAFETY: zeroed addrinfo is a valid initial state for all C struct fields.
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    // AF_UNSPEC: accept both IPv4 (AF_INET) and IPv6 (AF_INET6) results.
    hints.ai_family = libc::AF_UNSPEC;
    hints.ai_socktype = sock_type;

    let mut res: *mut libc::addrinfo = std::ptr::null_mut();
    // SAFETY: host_c, svc_c, and hints are all valid for the duration of the call.
    let rc = unsafe {
        libc::getaddrinfo(
            host_c.as_ptr(),
            svc_c.as_ptr(),
            &raw const hints,
            &raw mut res,
        )
    };
    if rc != 0 {
        // SAFETY: gai_strerror is valid for any non-zero gai error code.
        let msg = unsafe { std::ffi::CStr::from_ptr(libc::gai_strerror(rc)) };
        return Err(Error::Resolve(msg.to_string_lossy().into_owned()));
    }
    let _guard = AddrInfoGuard(res);

    let mut ai = res;
    while !ai.is_null() {
        // SAFETY: ai is a valid addrinfo pointer from getaddrinfo.
        let (family, typ, protocol, addr, addrlen) = unsafe {
            let a = &*ai;
            (
                a.ai_family,
                a.ai_socktype,
                a.ai_protocol,
                a.ai_addr,
                a.ai_addrlen,
            )
        };
        // SAFETY: valid socket(2) arguments from getaddrinfo; SOCK_CLOEXEC avoids fd leaks.
        let raw_fd = unsafe { libc::socket(family, typ | libc::SOCK_CLOEXEC, protocol) };
        if raw_fd >= 0 {
            // SAFETY: addr and addrlen are valid (from getaddrinfo, guard still alive).
            if unsafe { libc::connect(raw_fd, addr, addrlen) } == 0 {
                // SAFETY: raw_fd is a valid owned fd after a successful connect.
                return Ok(unsafe { OwnedFd::from_raw_fd(raw_fd) });
            }
            // SAFETY: raw_fd is a valid, unclaimed fd.
            unsafe { libc::close(raw_fd) };
        }
        // SAFETY: ai is a valid addrinfo pointer; ai_next may be null.
        ai = unsafe { (*ai).ai_next };
    }

    Err(Error::NoAddress(format!("{host}:{service}")))
}

/// Bind a `SOCK_STREAM` socket on `service` (name or port number string) and
/// listen with the given backlog.
///
/// `AI_PASSIVE` with a null node name causes `getaddrinfo` to return
/// `INADDR_ANY` (0.0.0.0), meaning the socket will accept connections on all
/// local interfaces — the conventional server binding.  Passing port "0" lets
/// the kernel pick an ephemeral port, which is then retrieved with `getsockname`.
///
/// `SO_REUSEADDR` is set so that the server can restart immediately after
/// a crash without waiting for TCP `TIME_WAIT` to expire (typically 2*MSL = 60s).
///
/// Returns `(fd, port)` where `port` is the actual bound port (useful when
/// `service` is `"0"`).
///
/// # Errors
///
/// Returns [`Error::Resolve`] if service resolution fails, [`Error::Io`] on
/// socket/bind/listen errors, or [`Error::Nul`] on invalid strings.
pub fn inet_listen(service: &str, backlog: i32) -> Result<(OwnedFd, u16)> {
    let svc_c = CString::new(service)?;

    // SAFETY: zeroed addrinfo is valid.
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    // AI_PASSIVE: use INADDR_ANY so the socket listens on all local interfaces.
    hints.ai_flags = libc::AI_PASSIVE;
    hints.ai_family = libc::AF_INET;
    hints.ai_socktype = libc::SOCK_STREAM;

    let mut res: *mut libc::addrinfo = std::ptr::null_mut();
    // SAFETY: null node = INADDR_ANY; svc_c and hints are valid.
    let rc = unsafe {
        libc::getaddrinfo(
            std::ptr::null(),
            svc_c.as_ptr(),
            &raw const hints,
            &raw mut res,
        )
    };
    if rc != 0 {
        // SAFETY: valid gai error code.
        let msg = unsafe { std::ffi::CStr::from_ptr(libc::gai_strerror(rc)) };
        return Err(Error::Resolve(msg.to_string_lossy().into_owned()));
    }
    let _guard = AddrInfoGuard(res);

    // SAFETY: res is non-null (getaddrinfo returned 0).
    let ai = unsafe { &*res };

    // SAFETY: valid socket(2) args from getaddrinfo; SOCK_CLOEXEC avoids fd leaks.
    let raw_fd = unsafe {
        libc::socket(
            ai.ai_family,
            ai.ai_socktype | libc::SOCK_CLOEXEC,
            ai.ai_protocol,
        )
    };
    if raw_fd < 0 {
        return Err(Error::Io(std::io::Error::last_os_error()));
    }
    // SAFETY: raw_fd is a freshly opened, valid file descriptor we now own.
    let owned = unsafe { OwnedFd::from_raw_fd(raw_fd) };

    rustix::net::sockopt::set_socket_reuseaddr(owned.as_fd(), true)?;

    // SAFETY: ai.ai_addr/addrlen are valid from getaddrinfo; _guard is still alive.
    if unsafe { libc::bind(owned.as_raw_fd(), ai.ai_addr, ai.ai_addrlen) } < 0 {
        return Err(Error::Io(std::io::Error::last_os_error()));
    }

    // SAFETY: socket is bound; backlog is a valid value.
    if unsafe { libc::listen(owned.as_raw_fd(), backlog) } < 0 {
        return Err(Error::Io(std::io::Error::last_os_error()));
    }

    // _guard drops here, freeing res; ai.ai_addr is no longer accessed after this.

    let port = rustix::net::getsockname(owned.as_fd())
        .ok()
        .and_then(|a| std::net::SocketAddr::try_from(a).ok())
        .map_or(0, |a| a.port());

    Ok((owned, port))
}

/// Create a Unix-domain socket and connect it to `path`.
///
/// # Errors
///
/// Returns [`Error::Rustix`] on socket creation, address construction, or
/// connect failure.
pub fn unix_connect(path: &Path, sock_type: SocketType) -> Result<OwnedFd> {
    let fd = rustix::net::socket(AddressFamily::UNIX, sock_type, None)?;
    let addr = SocketAddrUnix::new(path)?;
    rustix::net::connect(fd.as_fd(), &addr)?;
    Ok(fd)
}

/// Create a Unix-domain socket and bind it to `path`.
///
/// The caller is responsible for removing `path` before calling this if a
/// stale socket file may exist.  Stream sockets must still be `listen`-ed on.
///
/// # Errors
///
/// Returns [`Error::Rustix`] on socket creation, address construction, or
/// bind failure.
pub fn unix_bind(path: &Path, sock_type: SocketType) -> Result<OwnedFd> {
    let fd = rustix::net::socket(AddressFamily::UNIX, sock_type, None)?;
    let addr = SocketAddrUnix::new(path)?;
    rustix::net::bind(fd.as_fd(), &addr)?;
    Ok(fd)
}

/// Format a raw `sockaddr` pointer as a human-readable IP address string.
///
/// # Safety
///
/// `addr` must point to a valid `sockaddr` whose `sa_family` is either
/// `AF_INET` or `AF_INET6`, and `addrlen` must be the correct size.
#[must_use]
pub unsafe fn sockaddr_to_string(addr: *const libc::sockaddr, _addrlen: libc::socklen_t) -> String {
    let family = i32::from(unsafe { (*addr).sa_family });
    match family {
        f if f == libc::AF_INET => {
            // SAFETY: caller guarantees AF_INET sockaddr_in layout.
            let sin = unsafe { &*(addr.cast::<libc::sockaddr_in>()) };
            let ip = std::net::Ipv4Addr::from(sin.sin_addr.s_addr.to_ne_bytes());
            let port = u16::from_be(sin.sin_port);
            format!("{ip}:{port}")
        }
        f if f == libc::AF_INET6 => {
            // SAFETY: caller guarantees AF_INET6 sockaddr_in6 layout.
            let sin6 = unsafe { &*(addr.cast::<libc::sockaddr_in6>()) };
            let ip = std::net::Ipv6Addr::from(sin6.sin6_addr.s6_addr);
            let port = u16::from_be(sin6.sin6_port);
            format!("[{ip}]:{port}")
        }
        other => format!("<unknown family {other}>"),
    }
}

/// Send a file descriptor over a Unix-domain socket via `SCM_RIGHTS`.
///
/// `SCM_RIGHTS` is a control message type (`cmsg`) that passes open file
/// descriptors between processes sharing a Unix-domain socket connection.
/// The kernel duplicates the fd into the receiver's fd table; the two processes
/// then share the same open file description (same offset, same flags).
/// This is how processes that don't share a parent can share file descriptors.
///
/// # Errors
///
/// Returns [`Error::Rustix`] on `sendmsg` failure.
pub fn send_fd(sock: impl AsFd, fd: BorrowedFd<'_>) -> Result<()> {
    use std::io::IoSlice;
    use std::mem::MaybeUninit;

    use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags};

    let fds = [fd];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut cmsg_buf = SendAncillaryBuffer::new(&mut space);
    cmsg_buf.push(SendAncillaryMessage::ScmRights(&fds));
    rustix::net::sendmsg(
        sock.as_fd(),
        &[IoSlice::new(b".")],
        &mut cmsg_buf,
        SendFlags::empty(),
    )?;
    Ok(())
}

/// Receive a file descriptor from a Unix-domain socket via `SCM_RIGHTS`.
///
/// # Errors
///
/// Returns [`Error::Rustix`] on `recvmsg` failure, or [`Error::AncillaryMissing`] if
/// no file descriptor was found in the ancillary data.
pub fn recv_fd(sock: impl AsFd) -> Result<OwnedFd> {
    use std::io::IoSliceMut;
    use std::mem::MaybeUninit;

    use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags};

    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut cmsg_buf = RecvAncillaryBuffer::new(&mut space);
    let mut byte = [0u8; 1];
    rustix::net::recvmsg(
        sock.as_fd(),
        &mut [IoSliceMut::new(&mut byte)],
        &mut cmsg_buf,
        RecvFlags::empty(),
    )?;
    cmsg_buf
        .drain()
        .find_map(|msg| {
            if let RecvAncillaryMessage::ScmRights(mut iter) = msg {
                iter.next()
            } else {
                None
            }
        })
        .ok_or_else(|| Error::AncillaryMissing("no fd in ancillary data".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_readn_writen_roundtrip() {
        let (r, w) = rustix::pipe::pipe().unwrap();
        let data = b"hello sockets lib";
        writen(w.as_fd(), data).unwrap();
        drop(w);
        let got = readn(r.as_fd(), data.len()).unwrap();
        assert_eq!(got, data);
    }

    #[test]
    fn test_read_line_stops_at_newline() {
        let (r, w) = rustix::pipe::pipe().unwrap();
        writen(w.as_fd(), b"line one\nextra").unwrap();
        drop(w);
        let line = read_line(r.as_fd()).unwrap();
        assert_eq!(line, "line one\n");
    }

    #[test]
    fn test_inet_listen_binds_port_zero() {
        let (_fd, port) = inet_listen("0", 5).unwrap();
        assert_ne!(port, 0, "kernel should assign a non-zero port");
    }

    #[test]
    fn test_inet_connect_to_listener() {
        let (_srv, port) = inet_listen("0", 1).unwrap();
        let _client = inet_connect("127.0.0.1", &port.to_string(), libc::SOCK_STREAM).unwrap();
    }
}
