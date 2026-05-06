# sockets — Sockets (TLPI §56–61)

Rust ports of the socket example programs from "The Linux Programming Interface" (Kerrisk, 2010), covering socket creation, address binding, connection management, stream vs. datagram communication, hostname and service resolution, ancillary data (fd passing and credential passing via `sendmsg`/`recvmsg`), and zero-copy file transfer.

Socket families covered: `AF_UNIX` (Unix-domain), `AF_INET` (IPv4), `AF_INET6` (IPv6).
Socket types covered: `SOCK_STREAM` (TCP / Unix stream), `SOCK_DGRAM` (UDP / Unix datagram).
Ancillary data: `SCM_RIGHTS` (file descriptor passing), `SCM_CREDENTIALS` / `SO_PASSCRED` (kernel-verified credential passing).

TLPI reference: Chapters 56–61 (§56–§61).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
Book home page: https://man7.org/tlpi/

---

## Library: `src/lib.rs`

The crate ships a shared helper library used by all binaries.

### I/O helpers

**`readn(fd, n)`** — reads exactly `n` bytes, looping on short reads. TCP is a byte stream: a single `read(2)` call may return fewer bytes than requested when the kernel receive buffer is partially filled, even without any error. This function retries until `n` bytes accumulate, returning `Error::ConnectionClosed` on EOF.

**`writen(fd, data)`** — writes all bytes in `data`, looping on short writes. Symmetric to `readn`; `write(2)` on a socket may write fewer bytes than requested when the send buffer is nearly full.

**`read_line(fd)`** — reads bytes one at a time until `'\n'` or EOF. Necessary because TCP has no record boundaries; a higher-level text protocol must define its own framing. Returns `Error::ConnectionClosed` when the peer has closed the connection before sending any bytes.

### Address resolution helpers

**`inet_connect(host, service, sock_type)`** — resolves `host:service` via `libc::getaddrinfo(3)` with `AF_UNSPEC` (accepts both IPv4 and IPv6 results in RFC 6724 preference order) and attempts to connect to each returned address in sequence, returning the first success. Uses `SOCK_CLOEXEC` to prevent fd leaks across `execve(2)`. An `AddrInfoGuard` RAII wrapper ensures `freeaddrinfo(3)` is called even on early return.

**`inet_listen(service, backlog)`** — resolves the service with `AI_PASSIVE` (causes `getaddrinfo` to return `INADDR_ANY`/0.0.0.0 instead of the loopback address), creates a socket, sets `SO_REUSEADDR` via `rustix::net::sockopt::set_socket_reuseaddr`, binds, and listens. Returns `(OwnedFd, port)` where `port` is the actual bound port retrieved via `rustix::net::getsockname`.

### Unix-domain helpers

**`unix_connect(path, sock_type)`** / **`unix_bind(path, sock_type)`** — thin wrappers around `rustix::net::socket` + `rustix::net::connect` / `rustix::net::bind` using `rustix::net::SocketAddrUnix` for type-safe Unix-domain addresses.

**`sockaddr_to_string(addr, addrlen)`** — formats a raw C `sockaddr*` pointer as a human-readable `"ip:port"` or `"[ipv6]:port"` string. Marked `unsafe` because the caller must guarantee the pointer is valid and `sa_family` is correct.

### SCM_RIGHTS helpers

**`send_fd(sock, fd)`** — sends an open file descriptor to another process over a Unix-domain socket using a `SCM_RIGHTS` control message. The kernel duplicates `fd` into the receiver's file descriptor table; the two processes then share the same open file description (same offset, same flags). Uses `rustix::net::SendAncillaryBuffer` + `rustix::net::sendmsg`.

**`recv_fd(sock)`** — receives a file descriptor passed via `SCM_RIGHTS`. Uses `rustix::net::RecvAncillaryBuffer` + `rustix::net::recvmsg`. Returns the first fd found in the ancillary data as an `OwnedFd`, or `Error::AncillaryMissing` if none was present.

### Error type

`sockets::Error` is a `thiserror`-derived enum covering `rustix::io::Errno`, `std::io::Error`, `NulError`, and the domain-specific `ConnectionClosed`, `Resolve`, `NoAddress`, and `AncillaryMissing` variants.

---

## Binaries

### `socknames` — [`src/bin/socknames.rs`](src/bin/socknames.rs)
**TLPI §56.5** | C source: [`socknames.c`](https://man7.org/tlpi/code/online/dist/sockets/socknames.c.html)

Demonstrates `getsockname(2)` and `getpeername(2)` on a live TCP connection. After `bind`/`listen`/`accept`/`connect`, both the local socket address and the remote peer address are available as a four-tuple (local-ip, local-port, remote-ip, remote-port) that uniquely identifies the connection in the kernel's socket table.

Implementation uses `std::net::TcpListener` and `std::net::TcpStream` from the standard library, which wrap `getsockname`/`getpeername` as `local_addr()` and `peer_addr()`. Binds to port 0 so the kernel allocates an ephemeral port, demonstrating that `getsockname` is the correct way to discover the assigned port after binding to 0.

**Crate usage:**
- `std::net::TcpListener::bind("127.0.0.1:0")` — creates an `AF_INET SOCK_STREAM` socket, calls `bind(2)` with `INADDR_LOOPBACK` and port 0
- `std::net::TcpListener::local_addr()` — wraps `getsockname(2)`; returns the address and the kernel-assigned port
- `std::net::TcpStream::peer_addr()` — wraps `getpeername(2)`; returns the remote endpoint address

---

### `t_gethostbyname` — [`src/bin/t_gethostbyname.rs`](src/bin/t_gethostbyname.rs)
**TLPI §59.8** | C source: [`t_gethostbyname.c`](https://man7.org/tlpi/code/online/dist/sockets/t_gethostbyname.c.html)

Hostname-to-address lookup using the modern `getaddrinfo(3)` API (the binary is named after the deprecated `gethostbyname(3)` it replaces). `gethostbyname` is not thread-safe (uses a static internal buffer), IPv4-only, and returns limited error information. `getaddrinfo` is thread-safe, protocol-agnostic (`AF_UNSPEC` returns both A and AAAA records), and provides detailed error codes.

Uses `AI_CANONNAME` to populate `ai_canonname` in the first result with the canonical hostname (following CNAME chains in DNS).

**Crate usage:**
- `libc::getaddrinfo` / `libc::freeaddrinfo` — no rustix or nix wrapper exists for `getaddrinfo`; `libc` is the correct choice per CLAUDE.md
- `libc::gai_strerror` — converts `getaddrinfo` error codes to human-readable strings
- `libc::addrinfo` — the result struct; iterated as a linked list via `ai_next`
- `libc::sockaddr_in` / `libc::sockaddr_in6` — cast from `ai_addr` after checking `sa_family`; raw bytes extracted into `std::net::Ipv4Addr` / `std::net::Ipv6Addr`

---

### `t_getservbyname` — [`src/bin/t_getservbyname.rs`](src/bin/t_getservbyname.rs)
**TLPI §59.9** | C source: [`t_getservbyname.c`](https://man7.org/tlpi/code/online/dist/sockets/t_getservbyname.c.html)

Service-name to port number lookup via `getservbyname(3)`, which reads `/etc/services` (or NSS equivalents). Demonstrates the legacy API and its limitations: not thread-safe (static internal buffer), returns no detailed error information. The `s_port` field is in network byte order and must be converted with `u16::from_be`.

**Crate usage:**
- `libc::getservbyname` — single-threaded safe; no rustix/nix wrapper; `libc` is the correct choice
- `libc::servent` — the result struct; `s_port` is `i16` in network byte order

---

### `list_host_addresses` — [`src/bin/list_host_addresses.rs`](src/bin/list_host_addresses.rs)
**TLPI §59.8** | C source: [`list_host_addresses.c`](https://man7.org/tlpi/code/online/dist/sockets/list_host_addresses.c.html)

Enumerates all IPv4 and IPv6 addresses for a hostname by iterating the full `addrinfo` linked list returned by `getaddrinfo`. A hostname may resolve to multiple addresses (DNS round-robin load balancing, multi-homed hosts, or both A and AAAA records). `AF_UNSPEC` with no `AI_CANONNAME` flag returns records in RFC 6724 preference order (IPv6 preferred on dual-stack hosts).

**Crate usage:**
- `libc::getaddrinfo` / `libc::freeaddrinfo` — same rationale as `t_gethostbyname`
- `libc::sockaddr_in` / `libc::sockaddr_in6` — cast from `ai_addr`; byte arrays extracted into `std::net::Ipv4Addr::from([u8;4])` / `std::net::Ipv6Addr::from([u8;16])`

---

### `us_xfr_sv` — [`src/bin/us_xfr_sv.rs`](src/bin/us_xfr_sv.rs)
**TLPI §57.3** | C source: [`us_xfr_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/us_xfr_sv.c.html)

Iterative Unix-domain `SOCK_STREAM` server. Binds to the filesystem path `/tmp/us_xfr`, accepts one client at a time, copies received data to stdout. Unix-domain stream sockets have lower overhead than TCP (no IP or TCP headers, no network stack processing) and inherit Unix filesystem permission semantics: the socket file's mode bits and owning user/group control who can connect.

The server removes any stale socket file from a previous run with `std::fs::remove_file` before binding, because `bind(2)` fails with `EADDRINUSE` if the path already exists as a socket.

**Crate usage:**
- `sockets::unix_bind` (lib helper) — `rustix::net::socket(AF_UNIX, SOCK_STREAM)` + `rustix::net::bind` with `SocketAddrUnix`
- `rustix::net::listen` — puts the socket in passive mode; `backlog=5` sets the kernel queue depth for unaccepted connections
- `rustix::net::accept` — blocks until a client connects, returns `OwnedFd` (RAII close on drop)
- `sockets::read_line` (lib helper) — reads one `'\n'`-terminated line from the connected fd

---

### `us_xfr_cl` — [`src/bin/us_xfr_cl.rs`](src/bin/us_xfr_cl.rs)
**TLPI §57.3** | C source: [`us_xfr_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/us_xfr_cl.c.html)

Unix-domain stream client: connects to `/tmp/us_xfr` and pipes stdin to the server. Does not bind to a path because the kernel assigns an anonymous address automatically for a client that only writes; the server does not need to reply. Demonstrates the minimal client pattern: `socket` → `connect` → `write`.

**Crate usage:**
- `sockets::unix_connect` (lib helper) — `rustix::net::socket(AF_UNIX, SOCK_STREAM)` + `rustix::net::connect` with `SocketAddrUnix::new(path)`
- `sockets::writen` (lib helper) — `rustix::io::write` in a retry loop

---

### `us_abstract_bind` — [`src/bin/us_abstract_bind.rs`](src/bin/us_abstract_bind.rs)
**TLPI §57.6** | C source: [`us_abstract.c`](https://man7.org/tlpi/code/online/dist/sockets/us_abstract.c.html)

Demonstrates Linux's abstract Unix-domain socket namespace. Names beginning with a NUL byte (`\0`) exist only in kernel memory, not on the filesystem. Benefits over pathname sockets: no stale files after crashes, no permission issues related to filesystem directories, automatic cleanup when all file descriptors referencing the name are closed.

`SocketAddrUnix::new_abstract_name` takes the name bytes *without* the leading `\0`; rustix prepends the NUL internally and sets the correct `sun_path` length to cover the full abstract name.

**Crate usage:**
- `rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None)` — creates `AF_UNIX SOCK_STREAM` socket
- `rustix::net::SocketAddrUnix::new_abstract_name` — constructs an abstract-namespace address; the resulting `sockaddr_un.sun_path[0]` is `\0`
- `rustix::net::bind` / `rustix::net::listen` / `rustix::net::connect` / `rustix::net::accept` — standard socket lifecycle calls

---

### `ud_ucase_sv` — [`src/bin/ud_ucase_sv.rs`](src/bin/ud_ucase_sv.rs)
**TLPI §57.4** | C source: [`ud_ucase_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/ud_ucase_sv.c.html)

Unix-domain datagram (`SOCK_DGRAM`) uppercase server. Illustrates an important property of `AF_UNIX SOCK_DGRAM`: unlike UDP, Unix datagrams are reliable, ordered, and message-boundary-preserving within a single host. The server must bind to a known path so clients can address it. `recvfrom` returns the sender's bound socket path alongside the data; the server uses that address with `sendto` to send the reply.

**Crate usage:**
- `sockets::unix_bind` — `rustix::net::socket(AF_UNIX, SOCK_DGRAM)` + `rustix::net::bind`
- `rustix::net::recvfrom` — returns `(bytes_received, RecvFlags, Option<SocketAddr>)`; the `Option<SocketAddr>` is the sender's address
- `rustix::net::sendto` — sends a datagram to the address returned by `recvfrom`

---

### `ud_ucase_cl` — [`src/bin/ud_ucase_cl.rs`](src/bin/ud_ucase_cl.rs)
**TLPI §57.4** | C source: [`ud_ucase_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/ud_ucase_cl.c.html)

Unix-domain datagram client. Differs from the stream client in two ways: it must explicitly bind to a path (`/tmp/ud_ucase_cl_<pid>`) so the server has a reply address, and each `sendto` specifies the server's path. The per-pid path avoids collisions between concurrent clients. The socket file is removed on exit.

**Crate usage:**
- `rustix::net::socket(AddressFamily::UNIX, SocketType::DGRAM, None)` — creates the client socket
- `rustix::net::SocketAddrUnix::new(path)` — filesystem-path Unix-domain address
- `rustix::net::bind` — required so the server can send the reply back to a named address
- `rustix::net::sendto` / `rustix::net::recvfrom` — connectionless send/receive pair

---

### `is_echo_sv` — [`src/bin/is_echo_sv.rs`](src/bin/is_echo_sv.rs)
**TLPI §60.2** | C source: [`is_echo_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/is_echo_sv.c.html)

Iterative (single-threaded) TCP echo server. Accepts one connection at a time; while serving a client, all other incoming connections queue in the kernel's accept backlog. The server loops: accept → echo lines → detect EOF (client close) → go back to accept.

**Crate usage:**
- `sockets::inet_listen` (lib helper) — `getaddrinfo(AI_PASSIVE)` + `socket` + `SO_REUSEADDR` + `bind` + `listen`; returns `(OwnedFd, port)`
- `rustix::net::accept` — blocks until a new connection arrives; returns `OwnedFd` that owns the connected socket
- `sockets::read_line` / `sockets::writen` — line-at-a-time echo over the TCP stream

---

### `is_echo_cl` — [`src/bin/is_echo_cl.rs`](src/bin/is_echo_cl.rs)
**TLPI §60.2** | C source: [`is_echo_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/is_echo_cl.c.html)

TCP echo client. Sends each line of stdin to the server and prints the echoed response. Uses `libc::SOCK_STREAM` as the sock_type argument to `inet_connect` so the underlying `getaddrinfo`+`socket`+`connect` path creates a TCP socket.

**Crate usage:**
- `sockets::inet_connect` (lib helper) — `libc::getaddrinfo` + `libc::socket(SOCK_STREAM | SOCK_CLOEXEC)` + `libc::connect`, iterating addresses
- `sockets::writen` / `sockets::read_line` — reliable write and line-framed read over the TCP byte stream
- `libc::SOCK_STREAM` — passed as the `sock_type` integer constant

---

### `is_echo_v2_sv` — [`src/bin/is_echo_v2_sv.rs`](src/bin/is_echo_v2_sv.rs)
**TLPI §59.11** | C source: [`is_echo_v2_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/is_echo_v2_sv.c.html)

Concurrent TCP echo server: spawns one OS thread per accepted connection via `std::thread::spawn`. The `OwnedFd` is moved into the thread closure; Rust's ownership system guarantees the fd is closed (and a TCP FIN is sent) when the thread exits, with no explicit cleanup code required. This is thread-per-client concurrency, which works for small numbers of clients but does not scale to thousands (use an async executor for that).

**Crate usage:**
- `sockets::inet_listen` (lib helper) — creates the listening socket
- `rustix::net::accept` — accepts on the main thread; the resulting `OwnedFd` is moved into the worker thread
- `std::thread::spawn(move || handle_client(&cl_fd))` — each client gets its own OS thread; the fd is dropped (FIN sent) when `handle_client` returns

---

### `is_echo_inetd_sv` — [`src/bin/is_echo_inetd_sv.rs`](src/bin/is_echo_inetd_sv.rs)
**TLPI §60.x** | C source: [`is_echo_inetd.c`](https://man7.org/tlpi/code/online/dist/sockets/is_echo_inetd.c.html)

Demonstrates the `inetd`/`xinetd` super-server model. `inetd` listens on configured ports, accepts connections, forks a child, and replaces the child's stdin/stdout/stderr with the connected socket fd using `dup2(2)`. The child service then simply reads from `stdin` and writes to `stdout`, unaware it is communicating over a socket. This binary implements that child-side pattern.

**Crate usage:**
- `rustix::stdio::stdin()` / `rustix::stdio::stdout()` — returns `BorrowedFd` for fd 0 and fd 1, which inetd has wired to the accepted socket
- `sockets::read_line` / `sockets::writen` — echo loop operating on the pre-wired fds

---

### `is_seqnum_sv` — [`src/bin/is_seqnum_sv.rs`](src/bin/is_seqnum_sv.rs)
**TLPI §60.1** | C source: [`is_seqnum_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/is_seqnum_sv.c.html)

Iterative TCP server that allocates globally-monotonic sequence numbers. Each client sends a text line containing a count N; the server responds with the current counter value and advances the counter by N. Demonstrates a simple stateful request/response protocol over TCP.

Uses `std::sync::atomic::AtomicU64` with `Ordering::Relaxed` for the counter — correct in a single-threaded server because there is no concurrent access and no ordering requirement relative to other memory operations.

**Crate usage:**
- `sockets::inet_listen` (lib helper) — creates the listening TCP socket
- `rustix::net::accept` — accepts each client connection
- `std::sync::atomic::AtomicU64::fetch_add(count, Ordering::Relaxed)` — atomically reads and advances the sequence counter

---

### `is_seqnum_cl` — [`src/bin/is_seqnum_cl.rs`](src/bin/is_seqnum_cl.rs)
**TLPI §60.1** | C source: [`is_seqnum_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/is_seqnum_cl.c.html)

TCP sequence-number client. Connects to the server, sends a count as a text line, and prints the returned sequence number. Illustrates a minimal text-line protocol compatible with `telnet`/`nc` debugging.

**Crate usage:**
- `sockets::inet_connect` (lib helper) — `getaddrinfo` + `socket(SOCK_STREAM)` + `connect`
- `sockets::writen` / `sockets::read_line` — reliable write followed by line-framed read
- `libc::SOCK_STREAM` — passed to `inet_connect`

---

### `is_seqnum_v2_sv` — [`src/bin/is_seqnum_v2_sv.rs`](src/bin/is_seqnum_v2_sv.rs)
**TLPI §59.12** | C source: [`is_seqnum_v2_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/is_seqnum_v2_sv.c.html)

Sequence-number server variant that explicitly demonstrates `SO_REUSEADDR`. Without this option, restarting a server that was recently killed may fail with `EADDRINUSE` for up to 2×MSL (≈ 60 seconds) while old connections linger in TCP's `TIME_WAIT` state. `SO_REUSEADDR` allows re-binding to a port held by a `TIME_WAIT` connection; it does not allow two active servers on the same port simultaneously (that would require `SO_REUSEPORT`).

`SO_REUSEADDR` is set inside `sockets::inet_listen` via `rustix::net::sockopt::set_socket_reuseaddr`, so all `inet_listen`-based servers in this crate benefit automatically.

**Crate usage:**
- `sockets::inet_listen` (lib helper, includes `SO_REUSEADDR`) — `rustix::net::sockopt::set_socket_reuseaddr(fd, true)` called before `bind`
- `rustix::net::accept` — iterative connection loop

---

### `is_seqnum_v2_cl` — [`src/bin/is_seqnum_v2_cl.rs`](src/bin/is_seqnum_v2_cl.rs)
**TLPI §59.12** | C source: [`is_seqnum_v2_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/is_seqnum_v2_cl.c.html)

Client for the v2 sequence-number server. Functionally identical to `is_seqnum_cl`; the `_v2` suffix reflects the server-side `SO_REUSEADDR` demonstration.

**Crate usage:**
- `sockets::inet_connect` / `sockets::writen` / `sockets::read_line` — same pattern as `is_seqnum_cl`
- `libc::SOCK_STREAM`

---

### `id_echo_sv` — [`src/bin/id_echo_sv.rs`](src/bin/id_echo_sv.rs)
**TLPI §61.1** | C source: [`id_echo_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/id_echo_sv.c.html)

Iterative UDP (`AF_INET SOCK_DGRAM`) echo server. Unlike TCP, there is no `listen`/`accept`; the server binds to a port and immediately enters the `recvfrom` loop. Each call to `recvfrom` returns one complete datagram (message boundaries are preserved in UDP) along with the sender's `SocketAddr`. The server echoes the datagram back using `sendto` with the sender's address.

`INADDR_UNSPECIFIED` (0.0.0.0) binds to all local interfaces. `getsockname` after `bind` retrieves the actual assigned port (useful when the port argument is 0).

**Crate usage:**
- `rustix::net::socket(AddressFamily::INET, SocketType::DGRAM, None)` — creates `AF_INET SOCK_DGRAM`
- `rustix::net::SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)` — `INADDR_ANY` binding address
- `rustix::net::bind` / `rustix::net::recvfrom` / `rustix::net::sendto` — bind-recvfrom-sendto UDP server loop
- `rustix::net::getsockname` — discovers the actual bound port after `bind`

---

### `id_echo_cl` — [`src/bin/id_echo_cl.rs`](src/bin/id_echo_cl.rs)
**TLPI §61.1** | C source: [`id_echo_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/id_echo_cl.c.html)

UDP echo client. Uses `connect(2)` on a `SOCK_DGRAM` socket to set a default destination address. Despite the name, `connect` on a UDP socket does not perform any handshake or send any packets; it records the peer address in the socket state so that subsequent `send(2)` calls need not specify a destination. It also filters incoming datagrams so that only those from the connected peer are received by `read(2)`.

**Crate usage:**
- `sockets::inet_connect` (lib helper) — `getaddrinfo` + `socket(SOCK_DGRAM)` + `connect`; for UDP, connect sets the default peer address only
- `rustix::net::send` — sends a datagram to the connected peer address (no destination needed)
- `rustix::io::read` — reads the echoed datagram; only accepts datagrams from the connected peer
- `libc::SOCK_DGRAM`

---

### `i6d_ucase_sv` — [`src/bin/i6d_ucase_sv.rs`](src/bin/i6d_ucase_sv.rs)
**TLPI §61.2** | C source: [`i6d_ucase_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/i6d_ucase_sv.c.html)

IPv6 UDP uppercase server. Identical structure to `id_echo_sv` but uses `AF_INET6` and `SocketAddrV6`. `Ipv6Addr::UNSPECIFIED` (`::`) is the IPv6 equivalent of `INADDR_ANY`. On dual-stack Linux systems without `IPV6_V6ONLY`, this socket may also accept IPv4-mapped addresses (`::ffff:x.y.z.w`).

**Crate usage:**
- `rustix::net::socket(AddressFamily::INET6, SocketType::DGRAM, None)` — creates `AF_INET6 SOCK_DGRAM`
- `rustix::net::SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0)` — `flowinfo=0, scope_id=0` is appropriate for global-scope addresses
- `rustix::net::bind` / `rustix::net::recvfrom` / `rustix::net::sendto` — UDP server loop over IPv6

---

### `i6d_ucase_cl` — [`src/bin/i6d_ucase_cl.rs`](src/bin/i6d_ucase_cl.rs)
**TLPI §61.2** | C source: [`i6d_ucase_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/i6d_ucase_cl.c.html)

IPv6 UDP client. Uses `connect(2)` on the `SOCK_DGRAM` socket (same semantics as `id_echo_cl`: no handshake, just records the peer for subsequent `send`/`recv`). Parses the IPv6 address from the command line directly into `std::net::Ipv6Addr`, bypassing `getaddrinfo` since a literal address string is provided.

**Crate usage:**
- `rustix::net::socket(AddressFamily::INET6, SocketType::DGRAM, None)` — creates IPv6 UDP socket
- `rustix::net::SocketAddrV6::new(addr, port, 0, 0)` — typed IPv6 socket address
- `rustix::net::connect` / `rustix::net::send` / `rustix::io::read` — connect-send-recv pattern

---

### `sendfile` — [`src/bin/sendfile.rs`](src/bin/sendfile.rs)
**TLPI §61.x** | C source: [`sendfile.c`](https://man7.org/tlpi/code/online/dist/sockets/sendfile.c.html)

Demonstrates `sendfile(2)` zero-copy transfer from a regular file to a socket. The kernel transfers data directly from the page cache to the socket send buffer without copying through a userspace buffer, saving two context switches and two memory copies compared to a `read`/`write` loop. This makes it significantly faster for serving static files (e.g., in an HTTP server).

Key constraints: the source fd must be a regular file (or block device); the destination fd must be a socket on Linux. The optional `offset` parameter allows controlling the read position without changing the fd's own file offset, enabling concurrent range transfers from the same fd.

Uses `rustix::net::socketpair` to create a connected `AF_UNIX SOCK_STREAM` socket pair in-process (normally used for parent-child IPC after `fork`), then transfers the file content into one end and reads it back from the other.

**Crate usage:**
- `rustix::fs::sendfile(out_fd, in_fd, offset, count)` — wraps `sendfile(2)`; `offset=None` advances the fd's file position
- `rustix::net::socketpair(AddressFamily::UNIX, SocketType::STREAM, SocketFlags::CLOEXEC, None)` — creates `(read_fd, write_fd)` anonymous connected socket pair; `CLOEXEC` prevents fd leak across `execve`
- `rustix::fs::open` — opens the temporary file for reading
- `tempfile::NamedTempFile` — creates the source file in a temporary directory

---

### `is_echo_v2_sv` — [`src/bin/is_echo_v2_sv.rs`](src/bin/is_echo_v2_sv.rs)
*(documented above in the sequential listing)*

---

### `read_line_buf` — [`src/bin/read_line_buf.rs`](src/bin/read_line_buf.rs)
**TLPI §61.x** | C source: (library utility demonstration)

Shows that a socket file descriptor can be wrapped in `std::io::BufReader` for efficient line-at-a-time reading. Without buffering, each `read_line` call would issue one `read(2)` syscall per character. `BufReader` amortises this by reading large chunks and buffering internally.

Uses `socketpair(2)` (creating an anonymous connected socket pair) to simulate a socket pipe in-process without networking. The write end is dropped after writing all data, which causes the read end to see EOF.

The `OwnedFd` is converted to a `std::fs::File` via `from_raw_fd(into_raw_fd())` — a zero-cost conversion that transfers ownership. The `SAFETY` comment explains the invariant: `into_raw_fd()` consumes the `OwnedFd`, so ownership transfers to `File`, which closes the fd on drop — preventing a double-close.

**Crate usage:**
- `rustix::net::socketpair(AddressFamily::UNIX, SocketType::STREAM, SocketFlags::CLOEXEC, None)` — creates the in-process socket pair
- `sockets::writen` — writes lines to the write end
- `std::io::BufReader<File>` — buffers reads from the read end; `lines()` iterator splits on `'\n'`

---

### `us_xfr_v2_sv` — [`src/bin/us_xfr_v2_sv.rs`](src/bin/us_xfr_v2_sv.rs)
**TLPI §57.5** | C source: [`us_xfr_v2_sv.c`](https://man7.org/tlpi/code/online/dist/sockets/us_xfr_v2_sv.c.html)

Unix-domain stream server that performs credential checking via `SO_PASSCRED`. When `SO_PASSCRED` is set on the connected socket (not the listener), the kernel automatically attaches kernel-verified `SCM_CREDENTIALS` ancillary data to the first message from the peer, regardless of whether the peer explicitly sends credentials. The server reads and logs the client's PID, UID, and GID before processing data — enabling access control decisions without a higher-level authentication protocol. This is how `sudo` and D-Bus verify caller identity over IPC.

**Crate usage:**
- `rustix::net::sockopt::set_socket_passcred(fd, true)` — sets `SO_PASSCRED` on the accepted connected socket; triggers kernel-side credential attachment
- `rustix::cmsg_space!(ScmCredentials(1))` — compile-time macro that computes the byte size needed for a control message buffer holding one `ucred` structure
- `rustix::net::RecvAncillaryBuffer::new(&mut space)` — typed ancillary data buffer for `recvmsg`
- `rustix::net::recvmsg` — receives data + ancillary control messages in one syscall
- `rustix::net::RecvAncillaryMessage::ScmCredentials(ucred)` — the pattern-matched variant containing `pid`, `uid`, `gid` as typed rustix values

---

### `us_xfr_v2_cl` — [`src/bin/us_xfr_v2_cl.rs`](src/bin/us_xfr_v2_cl.rs)
**TLPI §57.5** | C source: [`us_xfr_v2_cl.c`](https://man7.org/tlpi/code/online/dist/sockets/us_xfr_v2_cl.c.html)

Unix-domain stream client that sends `SCM_CREDENTIALS` as the first message after connecting. The credential message uses `sendmsg` with a `SCM_CREDENTIALS` control message carrying this process's real PID, UID, and GID (obtained from `rustix::process::getpid/uid/gid`). Subsequent data is sent with the simpler `writen` helper.

The kernel validates credentials before delivery: an unprivileged process may only claim its own real UID/GID, preventing impersonation.

**Crate usage:**
- `rustix::process::getpid()` / `rustix::process::getuid()` / `rustix::process::getgid()` — retrieves real process identity as typed rustix values
- `rustix::net::UCred { pid, uid, gid }` — typed credentials struct
- `rustix::net::SendAncillaryBuffer::new(&mut space)` / `SendAncillaryMessage::ScmCredentials(creds)` — builds the `SCM_CREDENTIALS` control message
- `rustix::cmsg_space!(ScmCredentials(1))` — computes the required buffer size
- `rustix::net::sendmsg` — sends data + credentials ancillary message in one syscall

---

### `scm_rights_send` — [`src/bin/scm_rights_send.rs`](src/bin/scm_rights_send.rs)
**TLPI §61.13** | C source: [`scm_rights_send.c`](https://man7.org/tlpi/code/online/dist/sockets/scm_rights_send.c.html)

Opens a file, binds to an abstract Unix stream socket (`\0rust_tlpi_scm_rights`), accepts one connection, and passes the open fd to the peer via `SCM_RIGHTS`. The kernel duplicates the fd into the receiver's file descriptor table; the receiver may end up with a different fd number but shares the same underlying open file description (same inode, same file offset, same access flags).

This mechanism is used by `systemd-socket-activation` and other privileged helpers to pass pre-opened privileged file descriptors to unprivileged daemons.

**Crate usage:**
- `rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None)` + `SocketAddrUnix::new_abstract_name` — abstract-namespace listener
- `rustix::net::bind` / `rustix::net::listen` / `rustix::net::accept` — passive socket lifecycle
- `sockets::send_fd(cl_fd, file.as_fd())` (lib helper) — calls `sendmsg` with a `SCM_RIGHTS` control message via `rustix::net::SendAncillaryBuffer`

---

### `scm_rights_recv` — [`src/bin/scm_rights_recv.rs`](src/bin/scm_rights_recv.rs)
**TLPI §61.13** | C source: [`scm_rights_recv.c`](https://man7.org/tlpi/code/online/dist/sockets/scm_rights_recv.c.html)

Connects to the abstract Unix stream socket and receives an open fd via `SCM_RIGHTS`, then reads file content through the transferred fd. The received fd is independent of the sender's: closing the sender's fd does not invalidate the receiver's copy. Both fds share the same open file description, so the receiver can read the file even though it never called `open(2)`.

**Crate usage:**
- `rustix::net::socket` + `SocketAddrUnix::new_abstract_name` + `rustix::net::connect` — connects to the abstract socket
- `sockets::recv_fd(fd)` (lib helper) — calls `recvmsg` + `RecvAncillaryBuffer` + `RecvAncillaryMessage::ScmRights`, returns `OwnedFd`
- `rustix::io::read` — reads file content through the received fd

---

### `scm_cred_send` — [`src/bin/scm_cred_send.rs`](src/bin/scm_cred_send.rs)
**TLPI §61.13** | C source: [`scm_cred_send.c`](https://man7.org/tlpi/code/online/dist/sockets/scm_cred_send.c.html)

Sends process credentials via `SCM_CREDENTIALS` over an abstract Unix datagram socket (`\0rust_tlpi_scm_cred`). Uses `connect(2)` on the `SOCK_DGRAM` socket to set the default destination address so subsequent `sendmsg` needs no address argument. The kernel validates credentials: an unprivileged process may only claim its own real PID, UID, and GID.

**Crate usage:**
- `rustix::net::socket(AddressFamily::UNIX, SocketType::DGRAM, None)` — Unix datagram socket
- `rustix::net::SocketAddrUnix::new_abstract_name` / `rustix::net::connect` — sets default peer address
- `rustix::net::UCred` / `rustix::net::SendAncillaryMessage::ScmCredentials` / `rustix::net::sendmsg` — constructs and sends the credentials control message

---

### `scm_cred_recv` — [`src/bin/scm_cred_recv.rs`](src/bin/scm_cred_recv.rs)
**TLPI §61.13** | C source: [`scm_cred_recv.c`](https://man7.org/tlpi/code/online/dist/sockets/scm_cred_recv.c.html)

Receives kernel-verified process credentials via `SCM_CREDENTIALS`. `SO_PASSCRED` must be set on the receiving socket before calling `recvmsg`; without it, `SCM_CREDENTIALS` messages are silently discarded. After `recvmsg`, the ancillary buffer is drained to extract `ScmCredentials` records.

**Crate usage:**
- `rustix::net::sockopt::set_socket_passcred(fd, true)` — enables `SCM_CREDENTIALS` delivery; must be set before receiving
- `rustix::net::SocketAddrUnix::new_abstract_name` / `rustix::net::bind` — binds the abstract-namespace datagram socket
- `rustix::cmsg_space!(ScmCredentials(1))` / `rustix::net::RecvAncillaryBuffer` / `rustix::net::recvmsg` — receives the message with ancillary data
- `RecvAncillaryMessage::ScmCredentials(ucred)` — extracts `ucred.pid`, `ucred.uid`, `ucred.gid` as typed values

---

### `scm_multi_send` — [`src/bin/scm_multi_send.rs`](src/bin/scm_multi_send.rs)
**TLPI §61.13** | C source: [`scm_multi_send.c`](https://man7.org/tlpi/code/online/dist/sockets/scm_multi_send.c.html)

Sends both an open file descriptor (`SCM_RIGHTS`) and process credentials (`SCM_CREDENTIALS`) in a single `sendmsg` call. Multiple control messages are pushed into a `SendAncillaryBuffer` in sequence; `rustix::cmsg_space!(ScmRights(1), ScmCredentials(1))` computes the combined buffer size. The kernel delivers both control messages atomically within the same `recvmsg` on the receiver side.

**Crate usage:**
- `rustix::cmsg_space!(ScmRights(1), ScmCredentials(1))` — computes buffer size for two control messages
- `rustix::net::SendAncillaryBuffer::new(&mut space)` — sized for both messages
- `cmsg_buf.push(SendAncillaryMessage::ScmRights(&fds))` + `cmsg_buf.push(SendAncillaryMessage::ScmCredentials(creds))` — chains two control messages into one `sendmsg` call
- `rustix::process::getpid/uid/gid` — identity for the credentials message

---

### `scm_multi_recv` — [`src/bin/scm_multi_recv.rs`](src/bin/scm_multi_recv.rs)
**TLPI §61.13** | C source: [`scm_multi_recv.c`](https://man7.org/tlpi/code/online/dist/sockets/scm_multi_recv.c.html)

Receives both `SCM_RIGHTS` and `SCM_CREDENTIALS` from a single `recvmsg`. Demonstrates that multiple independent control messages are concatenated in the ancillary buffer as a chain of `cmsghdr` structs, each with its own `cmsg_level`/`cmsg_type` header. `RecvAncillaryBuffer::drain()` iterates them in order.

`SO_PASSCRED` is required on the receiving socket to accept `SCM_CREDENTIALS` messages.

**Crate usage:**
- `rustix::net::sockopt::set_socket_passcred(fd, true)` — enables credential delivery on the receiving side
- `rustix::cmsg_space!(ScmRights(1), ScmCredentials(1))` / `rustix::net::RecvAncillaryBuffer` / `rustix::net::recvmsg` — receives both control messages at once
- `RecvAncillaryMessage::ScmRights(mut iter)` — yields `OwnedFd` values; reads file content via `rustix::io::read`
- `RecvAncillaryMessage::ScmCredentials(ucred)` — extracts `pid`, `uid`, `gid`

---

## Key Linux kernel concepts

### Socket address families

| Family | Use | Addressing |
|--------|-----|------------|
| `AF_UNIX` | IPC within a host | Filesystem path or abstract name (Linux `\0` prefix) |
| `AF_INET` | IPv4 network | 32-bit IP + 16-bit port |
| `AF_INET6` | IPv6 network | 128-bit IP + 16-bit port + flow info + scope id |

### Stream vs. datagram

| Property | `SOCK_STREAM` (TCP/Unix stream) | `SOCK_DGRAM` (UDP/Unix datagram) |
|----------|---------------------------------|----------------------------------|
| Reliability | Guaranteed delivery + ordering | Best-effort (UDP); reliable in-order (Unix datagram) |
| Boundaries | Byte stream — no record boundaries | Message boundaries preserved |
| Connection | Required (`connect`/`listen`/`accept`) | Connectionless (or pseudo-connected with `connect`) |
| Client bind | Not required | Required for server reply address (Unix datagram) |

### `SO_REUSEADDR` vs. `TIME_WAIT`

TCP connections can linger in `TIME_WAIT` state for up to 2×MSL (≈ 60 seconds) after the active closer sends its final FIN. Without `SO_REUSEADDR`, `bind(2)` on the same port fails with `EADDRINUSE`. Setting `SO_REUSEADDR` before `bind` allows the port to be re-used while old connections are still in `TIME_WAIT`, enabling fast server restart during development. All servers in this crate using `inet_listen` benefit automatically.

### Abstract Unix socket namespace

Linux extends `AF_UNIX` with an abstract namespace: socket names beginning with `\0` exist only in kernel memory. Advantages: no stale socket files after crashes, no filesystem permissions on the socket path, automatic cleanup when all references are closed. This is a Linux-specific extension not available on macOS or BSD systems.

### Ancillary data: `sendmsg`/`recvmsg` with control messages

`sendmsg(2)` and `recvmsg(2)` extend the normal `send`/`recv` interface with a `struct msghdr` that includes an optional ancillary data buffer (`msg_control`/`msg_controllen`). Ancillary data is a chain of `cmsghdr` structs, each identifying a control message type via `cmsg_level` and `cmsg_type`.

Two control message types are relevant here:

- **`SCM_RIGHTS`** (`cmsg_level = SOL_SOCKET, cmsg_type = SCM_RIGHTS`): passes an array of open file descriptors. The kernel duplicates each fd into the receiver's fd table. The two processes share the underlying open file description. Works only over `AF_UNIX` sockets.

- **`SCM_CREDENTIALS`** (`cmsg_level = SOL_SOCKET, cmsg_type = SCM_CREDENTIALS`): passes a `struct ucred { pid, uid, gid }`. The kernel validates the credentials (an unprivileged sender may only claim its own real PID/UID/GID), making this a trustworthy identity mechanism. The receiving socket must have `SO_PASSCRED` set.

The `rustix::cmsg_space!` macro computes the correct buffer size at compile time, accounting for alignment padding between `cmsghdr` entries.

### `sendfile(2)` zero-copy

`sendfile(2)` transfers data from a file fd to a socket fd entirely within the kernel, bypassing userspace. The source must be a regular file; the destination must be a socket on Linux. The `offset` parameter allows range transfers without altering the fd's file position, enabling concurrent transfers from the same open file description.

---

## Crate selection rationale

| Need | Crate chosen | Reason |
|------|-------------|--------|
| `socket`, `bind`, `listen`, `accept`, `connect`, `sendto`, `recvfrom`, `send`, `getsockname`, `socketpair`, `sendmsg`, `recvmsg`, `setsockopt` | `rustix` | Safe, typed wrappers; owns the `OwnedFd` lifetime |
| `getaddrinfo`, `freeaddrinfo`, `gai_strerror` | `libc` | No `rustix` or `nix` wrapper exists for `getaddrinfo` |
| `getservbyname` | `libc` | No `rustix` or `nix` wrapper exists |
| `sendfile` | `rustix::fs::sendfile` | Available in rustix |
| `SO_REUSEADDR`, `SO_PASSCRED` socket options | `rustix::net::sockopt` | Typed sockopt API |
| `getsockname`/`getpeername` in `socknames` | `std::net` | Sufficient for the in-process demo |

---

## Building and running

```bash
# Build all sockets binaries
cargo build -p sockets

# Run unit tests (library helpers)
cargo nextest run -p sockets

# Run integration tests (requires binaries to be built)
cargo nextest run -p sockets --test integration

# Example: Unix stream transfer
cargo run -p sockets --bin us_xfr_sv &
echo "hello" | cargo run -p sockets --bin us_xfr_cl

# Example: TCP echo server
cargo run -p sockets --bin is_echo_sv -- 8080 &
cargo run -p sockets --bin is_echo_cl -- 127.0.0.1 8080

# Example: UDP echo server
cargo run -p sockets --bin id_echo_sv -- 9090 &
cargo run -p sockets --bin id_echo_cl -- 127.0.0.1 9090 hello

# Example: IPv6 UDP uppercase
cargo run -p sockets --bin i6d_ucase_sv -- 9091 &
cargo run -p sockets --bin i6d_ucase_cl -- ::1 9091 hello ipv6

# Example: fd passing
cargo run -p sockets --bin scm_rights_send -- /etc/hostname &
cargo run -p sockets --bin scm_rights_recv

# Example: multi ancillary (fd + credentials)
cargo run -p sockets --bin scm_multi_send -- /etc/hostname &
cargo run -p sockets --bin scm_multi_recv
```
