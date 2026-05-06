# io_uring — io_uring (TLPI §63 supplement / Linux 5.1+)

`io_uring` is Linux's high-performance asynchronous I/O interface, introduced in kernel 5.1
(Jens Axboe, 2019). It replaces the older `aio(7)` interface with a design centred on two
lock-free shared-memory ring buffers between user space and the kernel:

- **Submission Queue (SQ)**: the application writes Submission Queue Entries (SQEs) describing
  I/O operations and advances the tail pointer.
- **Completion Queue (CQ)**: the kernel writes Completion Queue Entries (CQEs) with operation
  results and advances the tail pointer; the application reads from the head.

The two `io_uring` syscalls are:

- **`io_uring_setup(2)`** — allocates and maps the rings, returning a file descriptor.
- **`io_uring_enter(2)`** — submits queued SQEs and optionally blocks until at least N CQEs are
  available.

An optional third syscall, **`io_uring_register(2)`**, registers resources (buffers, files, ring
fds) with the kernel so repeated per-I/O overhead is eliminated.

Each SQE encodes one operation (`IORING_OP_*`), a file descriptor, a buffer pointer, a length,
an offset, flags, and a 64-bit `user_data` cookie that the kernel echoes back verbatim in the
matching CQE. The CQE carries the `user_data`, a result code (matching the equivalent synchronous
syscall return value), and flags bits such as `IORING_CQE_F_MORE`.

TLPI reference: Chapter 63 (advanced I/O) and its Linux 5.1+ supplement.
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI home: https://man7.org/tlpi/

---

## Dependencies

| Crate | Version | Role |
|---|---|---|
| `io-uring` | 0.7 | Safe Rust wrappers around `io_uring_setup`/`enter`/`register` and the SQE opcode builder API |
| `anyhow` | workspace | Error propagation in `main()` |
| `libc` | workspace | `libc::iovec` (required by `register_buffers`), `libc::close`, raw `libc::syscall` for unwrapped opcodes |
| `tempfile` | workspace | Temp files in `linked_ops` binary and integration tests |

---

## Binaries

### `basic_read` — [`src/bin/basic_read.rs`](src/bin/basic_read.rs)

**Linux concept: minimal io_uring lifecycle with `IORING_OP_READ` (kernel 5.6+)**

Demonstrates the five-step io_uring lifecycle in its simplest form:

1. **Setup** — `IoUring::new(8)` calls `io_uring_setup(2)` with queue depth 8. The kernel rounds
   this up to the next power of two (8 is already a power of two). Two ring buffers are `mmap`'d
   into the process's address space; no further setup is needed.

2. **Build SQE** — `opcode::Read::new(fd, buf_ptr, len).build().user_data(0x42)` constructs an
   SQE for `IORING_OP_READ`. This opcode is semantically equivalent to `pread(2)` at a given
   offset (default 0). The `user_data` value `0x42` is an opaque tag the kernel will echo in the
   corresponding CQE.

3. **Submit** — `ring.submission().push(&read_e)` writes the SQE into the SQ ring and advances
   the tail. The `unsafe` block is required because the ring trusts the caller to keep all
   referenced buffers and file descriptors alive until the operation completes.

4. **Wait** — `ring.submit_and_wait(1)` issues a single `io_uring_enter(2)` syscall that both
   flushes pending SQEs to the kernel and blocks until at least 1 CQE is available. Combining
   submit and wait into one syscall reduces syscall overhead compared to separate submit + poll.

5. **Drain CQ** — `ring.completion().next()` reads the CQE from the completion ring. The CQE
   `result` field mirrors the return value of the equivalent synchronous syscall: a negative
   value is a negated `errno`, a non-negative value is the byte count.

Unlike `read(2)`, the calling thread blocks only in `submit_and_wait` — not inside a kernel
lock held while performing I/O — allowing other threads to continue using the ring concurrently.

**Crate usage:**
- `io_uring::IoUring::new(depth)` — calls `io_uring_setup(2)`; maps SQ, CQ, and SQE arrays into
  the process address space via `mmap`.
- `io_uring::opcode::Read::new(fd, ptr, len)` — constructs an SQE for `IORING_OP_READ`; the
  builder's `.offset()`, `.flags()`, and `.user_data()` methods set the corresponding SQE fields.
- `io_uring::types::Fd(raw_fd)` — wraps a raw OS file descriptor for use in SQE opcodes,
  distinguishing it from a registered-file index (`types::Fixed`).
- `ring.submission().push(&sqe)` — writes the SQE into the shared memory ring; `unsafe` because
  the ring does not own the buffers pointed to by the SQE.
- `ring.submit_and_wait(n)` — issues `io_uring_enter(2)` with `IORING_ENTER_GETEVENTS` and
  `min_complete = n`.
- `ring.completion().next()` — reads a CQE from the completion ring and advances the head.

---

### `fixed_buffers` — [`src/bin/fixed_buffers.rs`](src/bin/fixed_buffers.rs)

**Linux concept: pre-registered (pinned) buffers with `IORING_OP_READ_FIXED` (kernel 5.1+)**

For each normal `IORING_OP_READ`, the kernel must pin the user-space buffer pages (preventing
the page-out daemon from reclaiming them) before DMA, then unpin them after. On high-throughput
paths this pin/unpin cycle is measurable overhead.

`IORING_REGISTER_BUFFERS` (`io_uring_register(2)` opcode 0) pre-registers a set of `iovec`
buffers with the ring: the kernel pins their pages once at registration time and holds a
`struct page **` array for the lifetime of the registration. Subsequent `IORING_OP_READ_FIXED`
and `IORING_OP_WRITE_FIXED` operations reference a buffer by its **slot index** in the
registered table rather than by pointer, bypassing the per-I/O pin/unpin.

The SQE still carries the base pointer (so the kernel can compute an intra-buffer offset for
partial operations), but the expensive `get_user_pages` path is skipped because the mapping is
already held.

`unregister_buffers()` explicitly releases the kernel's page pin. Without it, pages remain pinned
until the ring fd is closed.

**Crate usage:**
- `libc::iovec { iov_base, iov_len }` — the POSIX scatter-gather element; `register_buffers`
  requires `&[libc::iovec]` because the `io-uring` crate's `Submitter::register_buffers` takes
  this type directly (a hard crate API constraint — `std::io::IoSliceMut` cannot be substituted
  even though it has the same memory layout, because the API is typed on `libc::iovec`).
- `ring.submitter().register_buffers(&[iov])` — calls `io_uring_register(2)` with opcode
  `IORING_REGISTER_BUFFERS`; pins the pages of all listed `iovec` regions.
- `io_uring::opcode::ReadFixed::new(fd, ptr, len, buf_index)` — constructs an SQE for
  `IORING_OP_READ_FIXED`; `buf_index` (here `0`) is the slot in the registered buffer table.
- `ring.submitter().unregister_buffers()` — calls `io_uring_register(2)` with opcode
  `IORING_UNREGISTER_BUFFERS`; releases the kernel-held page pins immediately.

---

### `linked_ops` — [`src/bin/linked_ops.rs`](src/bin/linked_ops.rs)

**Linux concept: ordered SQE chains with `IOSQE_IO_LINK` (kernel 5.3+)**

By default, io_uring may execute SQEs in any order and concurrently. The `IOSQE_IO_LINK` flag
on an SQE creates a **hard sequential dependency**: the next SQE in the ring is not dispatched
until the flagged one has completed. A dependency chain can be arbitrarily long; the last SQE
in the chain omits the flag.

If any SQE in a chain fails (non-zero `errno` result), all subsequent linked SQEs are
immediately cancelled with `-ECANCELED`, so the chain is treated atomically for error
propagation purposes. This lets callers express ordered sequences — write-then-read,
open-then-stat-then-close, etc. — without polling between steps or re-entering the ring.

**Critical submission constraint**: all SQEs in a chain must be pushed to the ring and submitted
in the same `submit` call so the kernel sees the complete chain atomically. If the chain is split
across two `io_uring_enter` calls, the linkage is broken and the operations may execute
concurrently.

This binary writes a known payload to a temp file (using standard `std::io::Write` for setup),
then submits a chained write+read pair via io_uring, and prints both CQE results.

**Crate usage:**
- `io_uring::squeue::Flags::IO_LINK` — sets the `IOSQE_IO_LINK` bit in the SQE flags field,
  marking the SQE as the head (or interior) of a dependency chain.
- `io_uring::opcode::Write::new(fd, ptr, len).offset(0)` — constructs an SQE for
  `IORING_OP_WRITE`; `.offset()` sets the file offset (equivalent to `pwrite(2)` position).
- Both SQEs are pushed before the single `submit_and_wait(2)` call, ensuring the kernel sees
  the chain in one `io_uring_enter` invocation.
- `ring.completion()` is iterated twice — once for the write CQE, once for the read CQE. The
  `user_data` values (`0x10` for write, `0x11` for read) let the caller identify which
  operation each CQE belongs to without relying on CQE ordering.
- `tempfile::NamedTempFile` — creates an unnamed temp file on a real filesystem path, required
  because `WriteFixed` / `IORING_OP_WRITE` need a seekable file descriptor.

---

### `multishot_accept` — [`src/bin/multishot_accept.rs`](src/bin/multishot_accept.rs)

**Linux concept: persistent multishot accept with `IORING_ACCEPT_MULTISHOT` (kernel 5.19+)**

A conventional `IORING_OP_ACCEPT` SQE is a one-shot operation: it is consumed after the first
connection is accepted and must be resubmitted for the next. For high-connection-rate servers
this creates a re-arm overhead — each accept requires a new SQE push and `io_uring_enter`.

`IORING_ACCEPT_MULTISHOT` (exposed as `opcode::AcceptMulti`) changes the model: the single SQE
stays armed in the kernel and the kernel posts one CQE per accepted connection indefinitely. Each
such CQE has `IORING_CQE_F_MORE` set in its flags field to signal that the SQE is still active
and more CQEs will follow. Only when the multishot is explicitly cancelled (e.g. via an
`IORING_OP_ASYNC_CANCEL` SQE) does `IORING_CQE_F_MORE` clear in the final CQE.

The CQE `result` for an accept operation carries the new connection's file descriptor, identical
to the value `accept4(2)` would return. This fd must be closed when the application is done with
the connection; here `libc::close` is used directly because the fd is a raw `i32` from the CQE,
not wrapped in a Rust type.

The binary binds an ephemeral TCP listener on `127.0.0.1:0`, spawns a background thread that
makes two `TcpStream::connect` calls, and loops in `submit_and_wait(1)` + CQE drain until two
connections have been accepted.

**Crate usage:**
- `io_uring::opcode::AcceptMulti::new(fd)` — constructs an `IORING_OP_ACCEPT` SQE with the
  `IORING_ACCEPT_MULTISHOT` flag set; the SQE remains armed after each completion.
- `ring.submit_and_wait(1)` — blocks until at least one new CQE (i.e. one new connection) is
  posted; no re-submission is needed between iterations.
- `ring.completion()` — iterator over all available CQEs; in a multishot scenario multiple CQEs
  may be present after a single wait.
- `libc::close(conn_fd)` — required because the accepted fd is a raw `i32` from `cqe.result()`,
  not a Rust-owned type; `unsafe` because passing an invalid fd would be UB at the kernel
  boundary.

---

### `registered_ring` — [`src/bin/registered_ring.rs`](src/bin/registered_ring.rs)

**Linux concept: ring-fd registration with `IORING_REGISTER_RING_FDS` (kernel 5.18+)**

Every `io_uring_enter(2)` invocation must resolve the ring file descriptor to an internal
`struct file *` by looking it up in the process's file-descriptor table — a data structure
protected by a spinlock. Under very high IOPS this per-syscall fd-table lookup becomes a
serialisation point.

`IORING_REGISTER_RING_FDS` (`io_uring_register(2)` opcode 20) lets the kernel **cache** the
`struct file *` for the ring fd in a per-task or per-CPU slot. When the application subsequently
calls `io_uring_enter` with `IORING_ENTER_REGISTERED_RING` set, the kernel skips the fd-table
lookup entirely and uses the cached pointer, reducing syscall overhead on hot I/O paths.

The `io-uring` 0.7 crate does not yet expose a safe wrapper for this registration opcode, so
this binary calls `io_uring_register(2)` directly via `libc::syscall(SYS_io_uring_register, ...)`.
The kernel receives a pointer to an `IoUringRsrcUpdate` struct (mirroring the UAPI
`struct io_uring_rsrc_update`) via `copy_from_user()`; `#[repr(C)]` is mandatory so the Rust
layout matches the C struct the kernel expects.

Setting `offset = u32::MAX` tells the kernel to allocate the next free registration slot rather
than requiring the caller to track slot availability manually.

After registration the binary performs a normal `IORING_OP_READ` to confirm the ring still
functions correctly — registration is transparent to the SQE/CQE flow and only affects the
internal `io_uring_enter` fast path.

**Crate usage:**
- `io_uring::IoUring::as_raw_fd()` — retrieves the ring's file descriptor for use in the raw
  `io_uring_register` syscall.
- `libc::syscall(libc::SYS_io_uring_register, ring_fd, opcode, arg_ptr, nr_args)` — issues the
  raw `io_uring_register(2)` syscall, required because `io-uring` 0.7 has no wrapper for
  `IORING_REGISTER_RING_FDS`. Returns the allocated slot index on success, or a negative errno.
- `IORING_REGISTER_RING_FDS = 20` — kernel UAPI constant from `linux/io_uring.h`; hardcoded
  because the `io-uring` crate does not re-export it.
- `#[repr(C)] struct IoUringRsrcUpdate` — mirrors `struct io_uring_rsrc_update` from the kernel
  UAPI header; `repr(C)` is non-negotiable because the kernel reads this struct directly from
  user space with `copy_from_user()`.
- `std::ptr::addr_of_mut!(update).cast::<libc::c_void>()` — takes the address of the stack
  struct without creating an intermediate reference, avoiding potential UB from the mutable
  reference aliasing rules.

---

## Integration tests — `tests/integration.rs`

Five integration tests launch the compiled binaries as child processes and assert on their
stdout. All file-based tests use `tempfile::NamedTempFile` to create isolated temporary files.

| Test | Binary under test | Assertion |
|---|---|---|
| `test_basic_read_reads_file` | `basic_read` | stdout contains the file content |
| `test_fixed_buffers_reads_file` | `fixed_buffers` | stdout contains the file content |
| `test_linked_ops_write_then_read` | `linked_ops` | stdout contains both CQE lines and the payload |
| `test_multishot_accept_two_connections` | `multishot_accept` | stdout confirms two accepts via multishot |
| `test_registered_ring_reads_after_registration` | `registered_ring` | stdout contains the registration slot line |

---

## Key design patterns and tradeoffs

### `user_data` as an operation tag

Every SQE carries a 64-bit `user_data` field the kernel echoes unchanged in the CQE. This lets a
single ring handle many concurrent in-flight operations without per-fd state: the application
maps `user_data` values to pending operation descriptors. These binaries use simple constants
(`0x42`, `0x43`, `0x10`, `0x11`, `0xac`) for clarity.

### Fixed buffers vs normal buffers

| Approach | SQE opcode | Buffer pin cost | Suitable for |
|---|---|---|---|
| Normal | `IORING_OP_READ` / `WRITE` | Per I/O (pin + unpin) | Low to medium IOPS |
| Fixed (registered) | `IORING_OP_READ_FIXED` / `WRITE_FIXED` | Once at registration | High-throughput I/O loops |

### `submit_and_wait(n)` vs `submit()`

`submit_and_wait(n)` combines submission and waiting into a single `io_uring_enter` syscall
(`IORING_ENTER_GETEVENTS | min_complete=n`). `submit()` returns immediately after flushing SQEs.
For simple single-operation programs `submit_and_wait(1)` is sufficient; for high-concurrency
servers with many in-flight operations, submitting and draining asynchronously (separate calls or
kernel-side polling with `IORING_SETUP_SQPOLL`) reduces latency further.

### `IORING_SETUP_SQPOLL` (not demonstrated here)

With `IORING_SETUP_SQPOLL`, a dedicated kernel thread polls the SQ for new entries, eliminating
the `io_uring_enter` syscall entirely on hot paths. The ring depth, CPU affinity, and idle
timeout are set at `io_uring_setup` time.

### One-shot vs multishot operations

Standard SQEs are consumed after one completion; the caller must resubmit for the next event.
Multishot SQEs (`IORING_OP_ACCEPT` with `IORING_ACCEPT_MULTISHOT`, `IORING_OP_RECV_MULTISHOT`)
remain armed and post unlimited CQEs until explicitly cancelled, eliminating per-event re-arm
cost.

### Linked SQEs vs independent SQEs

Independent SQEs may execute concurrently in any order. `IOSQE_IO_LINK` forces sequential
execution within a chain with automatic cancellation on failure. `IOSQE_IO_HARDLINK` is similar
but does not cancel subsequent links on non-fatal errors.

---

## Running the binaries

```bash
# Read a file via basic io_uring
cargo run -p io_uring --bin basic_read -- /etc/hostname

# Read via pre-registered (pinned) buffer
cargo run -p io_uring --bin fixed_buffers -- /etc/hostname

# Chained write-then-read (uses an internal temp file)
cargo run -p io_uring --bin linked_ops

# Multishot accept (binds an ephemeral port, accepts 2 connections)
cargo run -p io_uring --bin multishot_accept

# Register ring fd, then read a file
cargo run -p io_uring --bin registered_ring -- /etc/hostname

# Run all integration tests
cargo nextest run -p io_uring
```

All binaries require Linux kernel 5.1+. `multishot_accept` requires 5.19+.
`registered_ring` requires 5.18+. `linked_ops` requires 5.3+. `basic_read` requires 5.6+
(the `IORING_OP_READ` opcode was added in 5.6; `IORING_OP_READV` is available from 5.1).
