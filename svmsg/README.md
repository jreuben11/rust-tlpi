# svmsg — System V Message Queues (TLPI §46)

System V message queues are a kernel-maintained IPC facility that allows
processes to exchange typed, variable-length messages through a persistent
in-kernel queue object.  Each queue is identified by a numeric `msqid`
returned by `msgget(2)`.  Messages carry an obligatory `mtype: c_long` field
(positive, non-zero) that acts as a priority tag: receivers can request a
specific type, the lowest available type up to a limit, or any type.

Core syscalls: `msgget(2)`, `msgsnd(2)`, `msgrcv(2)`, `msgctl(2)`.

Key kernel concepts covered:

- **`struct msgbuf` layout** — `#[repr(C)]` struct with a `mtype: c_long` header
  followed by a variable-length data buffer.  The kernel only stores and copies
  the `mtext` portion; `mtype` is kept in the queue's linked list header.
- **Typed receive semantics** — `msgrcv` `msgtyp` argument: `0` = any type; `> 0`
  = exact type match; `< 0` = lowest-numbered type ≤ `|msgtyp|`.
- **`IPC_NOWAIT`** — makes `msgsnd`/`msgrcv` return `EAGAIN` immediately when the
  queue is full or empty instead of blocking.
- **`MSG_NOERROR`** — silently truncates a message that is longer than the buffer
  rather than returning `E2BIG`.
- **`msgctl` control operations** — `IPC_STAT` (query metadata), `IPC_SET`
  (modify writable fields), `IPC_RMID` (destroy queue, waking all blocked callers
  with `EIDRM`).
- **Capacity limits** — `msg_qbytes` in `msqid_ds` caps the total bytes of all
  queued messages; the system default is visible in `/proc/sys/kernel/msgmnb`.
  Per-message size is limited by `/proc/sys/kernel/msgmax`.
- **`/proc/sysvipc/msg`** — Linux pseudo-file that lists every live queue without
  requiring iteration over numeric IDs.

**Why `libc` throughout:** nix 0.29–0.31 does not expose any SysV IPC wrappers
(`msgget`, `msgsnd`, `msgrcv`, `msgctl`, `ftok`).  There is no maintained
third-party crate covering the full suite, so `libc` is the only option.

TLPI reference: [Chapter 46](https://man7.org/tlpi/)
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `svmsg_create` — [`src/bin/svmsg_create.rs`](src/bin/svmsg_create.rs)

**TLPI §46.1** | C source: [`svmsg_create.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_create.c.html)

Creates or opens a System V message queue.  The program maps its flags
(`-c`, `-x`, `-k`, `-p`) onto the `IPC_CREAT` / `IPC_EXCL` bit mask and
calls `msgget(2)` once.  Printing the returned integer `msqid` to stdout
makes the identifier scriptable for subsequent send/receive calls.

The `-p` flag passes `IPC_PRIVATE` as the key, which always creates a new
anonymous queue even if a queue with the same key already exists.  The `-k`
flag accepts a user-supplied numeric key for a named queue.  The `-x` flag
adds `IPC_EXCL` so `msgget` returns `EEXIST` when the queue is already
present, preventing silent reuse of a stale IPC object.

**`libc` usage:**

- `libc::msgget(key, flags)` — the only way to create or open a SysV message
  queue on Linux; absent from `rustix` and `nix`.  The `flags` argument merges
  the permission bits (e.g. `0o600`) with `IPC_CREAT`/`IPC_EXCL` in a single
  `c_int`.  Returns the queue identifier on success or `-1` on error.
- `libc::IPC_PRIVATE`, `libc::IPC_CREAT`, `libc::IPC_EXCL` — integer flag
  constants that are part of the POSIX/SysV IPC ABI and are only exposed
  through the `libc` crate.
- `libc::msgctl(id, IPC_RMID, null_mut())` — used in the test helpers to
  clean up queues created during the test run.

---

### `svmsg_send` — [`src/bin/svmsg_send.rs`](src/bin/svmsg_send.rs)

**TLPI §46.2** | C source: [`svmsg_send.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_send.c.html)

Appends a typed text message to an existing queue.  The `#[repr(C)]` struct
`MsgBuf` models the kernel `msgbuf` layout exactly: a `c_long mtype` header
followed by a `[u8; 4096]` data buffer.  Only the bytes that carry actual
text are passed to `msgsnd` as the `msgsz` argument; the kernel stores that
exact byte count with the message.

The `-n` flag adds `IPC_NOWAIT` so `msgsnd` returns `EAGAIN` immediately
when the queue has reached its `msg_qbytes` capacity, rather than blocking
until another process consumes a message.

**`libc` usage:**

- `libc::msgsnd(msqid, msgp, msgsz, msgflg)` — sends a message to the queue
  identified by `msqid`.  `msgp` must point to a `struct msgbuf`-compatible
  buffer whose first field is a positive `long`.  `msgsz` is the byte count
  of the data portion only (excluding `mtype`).
- `std::ptr::addr_of!(buf).cast::<libc::c_void>()` — obtains a raw pointer
  to the `MsgBuf` without creating an intermediate reference, satisfying the
  `*const c_void` parameter of `libc::msgsnd`.
- `libc::IPC_NOWAIT` — flag constant from the SysV IPC ABI.

---

### `svmsg_receive` — [`src/bin/svmsg_receive.rs`](src/bin/svmsg_receive.rs)

**TLPI §46.3** | C source: [`svmsg_receive.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_receive.c.html)

Removes and returns one message from a queue.  The type-selection semantics
of `msgrcv` are exercised via the `-t` flag:

| `-t` value | Kernel behaviour |
|---|---|
| `0` (default) | Remove the first (oldest) message regardless of type |
| `> 0` | Remove the first message of exactly that type |
| `< 0` | Remove the first message whose type is the lowest type ≤ `|value|` |

The `-e` flag sets `MSG_NOERROR`, instructing the kernel to silently truncate
a message whose data exceeds `MAX_TEXT` (4096 bytes) instead of returning
`E2BIG`.  Without this flag a too-large message stays in the queue.

The returned byte count `n` from `msgrcv` is the actual data length (not
including `mtype`); the implementation converts it with `usize::try_from(n)`
after confirming it is non-negative.

**`libc` usage:**

- `libc::msgrcv(msqid, msgp, msgsz, msgtyp, msgflg)` — removes the selected
  message from the queue into `msgp`.  `msgsz` is the buffer capacity for the
  data portion.  Returns the number of bytes placed in `mtext`, or `-1` on
  error.
- `std::ptr::addr_of_mut!(buf).cast::<libc::c_void>()` — mutable raw pointer
  without intermediate `&mut` reference.
- `libc::IPC_NOWAIT`, `libc::MSG_NOERROR` — SysV flag constants.

---

### `svmsg_rm` — [`src/bin/svmsg_rm.rs`](src/bin/svmsg_rm.rs)

**TLPI §46.4** | C source: [`svmsg_rm.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_rm.c.html)

Destroys one or more message queues given their numeric identifiers.
`msgctl(IPC_RMID)` is immediate and unconditional: the queue object is
deleted from the kernel, all messages are discarded, and any process blocked
in `msgsnd` or `msgrcv` on that queue is woken with `EIDRM`.

Because this is a system-wide destructive operation the binary is tagged
`[A]`.  Its unit test for the live-queue teardown path is guarded by
`#[ignore]` and the `TLPI_ALLOW_DESTRUCTIVE=1` environment variable gate.

**`libc` usage:**

- `libc::msgctl(msqid, libc::IPC_RMID, std::ptr::null_mut())` — destroys the
  queue.  The third argument (`buf`) is `NULL` for `IPC_RMID`; passing anything
  else is undefined behaviour.  Returns `0` on success or `-1` on error.

---

### `svmsg_chqbytes` — [`src/bin/svmsg_chqbytes.rs`](src/bin/svmsg_chqbytes.rs)

**TLPI §46.5** | C source: [`svmsg_chqbytes.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_chqbytes.c.html)

Updates the `msg_qbytes` field of a queue's `msqid_ds` structure, which
controls the maximum total byte capacity of all messages the queue may hold
simultaneously.  The operation is a two-step read-modify-write:

1. `msgctl(IPC_STAT)` reads the complete `msqid_ds` so that the permission
   fields and timestamps are preserved in the subsequent write.
2. The code modifies only `ds.msg_qbytes`, then calls `msgctl(IPC_SET)`.

Raising `msg_qbytes` above the system default (`/proc/sys/kernel/msgmnb`,
typically 16384 bytes) requires the `CAP_SYS_RESOURCE` capability; the kernel
returns `EPERM` otherwise.  The Rust type `libc::msglen_t` is used for
`msg_qbytes` to match the kernel's `unsigned long` field exactly.

**`libc` usage:**

- `libc::msqid_ds` — the kernel queue descriptor struct; accessed via the `libc`
  crate because neither `rustix` nor `nix` expose it.
- `libc::msgctl(msqid, libc::IPC_STAT, &raw mut ds)` — fills `ds` with current
  queue metadata.  Using `&raw mut` (Edition 2024 raw reference syntax) avoids
  creating a Rust reference to a `MaybeUninit`-equivalent struct.
- `libc::msgctl(msqid, libc::IPC_SET, &raw mut ds)` — writes back the modified
  `msqid_ds`.  Only `msg_perm.uid`, `msg_perm.gid`, `msg_perm.mode`, and
  `msg_qbytes` are honoured; other fields are ignored by the kernel.
- `libc::msglen_t` — the correct Rust alias for the `unsigned long` type of
  `msg_qbytes` on the current platform.

---

### `svmsg_info` — [`src/bin/svmsg_info.rs`](src/bin/svmsg_info.rs)

**TLPI §46.6** | C source: [`svmsg_info.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_info.c.html)

Displays the full `msqid_ds` metadata for a single queue: message count
(`msg_qnum`), byte capacity (`msg_qbytes`), PIDs of the last sender
(`msg_lspid`) and receiver (`msg_lrpid`), and the three POSIX timestamps
(`msg_stime`, `msg_rtime`, `msg_ctime`).

The kernel stores timestamps as `__kernel_time_t` (signed 64-bit seconds
on 64-bit Linux).  The `libc::msqid_ds` struct exposes them as `msg_stime`,
`msg_rtime`, and `msg_ctime` directly; the implementation prints them as raw
epoch integers.

**`libc` usage:**

- `libc::msqid_ds` — queue metadata struct returned by `IPC_STAT`; not
  available through any safe wrapper.
- `libc::msgctl(msqid, libc::IPC_STAT, &raw mut ds)` — populates all fields
  of `ds`.  Using `std::mem::zeroed()` to initialize before the call is safe
  because the kernel overwrites every meaningful field on success; the zero
  initialization avoids uninitialized-read undefined behaviour in the error
  path where partial writes may have occurred.
- Fields `msg_lspid` and `msg_lrpid` are `libc::pid_t` (`i32`) in the kernel
  struct; they record the PIDs of the most recent `msgsnd` and `msgrcv`
  callers and are reset to `0` when no send/receive has occurred yet.

---

### `svmsg_ls` — [`src/bin/svmsg_ls.rs`](src/bin/svmsg_ls.rs)

**TLPI §46.7** | C source: [`svmsg_ls.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_ls.c.html)

Lists all System V message queues currently live on the system by reading
`/proc/sysvipc/msg`.  The Linux kernel maintains this pseudo-file directly;
each non-header line contains the queue key, msqid, owner UID, permission
mode, current byte count, message count, send time, receive time, and change
time, separated by spaces.

This is the idiomatic Linux approach: instead of iterating over all possible
numeric identifiers (0 to `INT_MAX`) and calling `msgctl(MSG_STAT)` for
each, a single `fs::read_to_string` retrieves the complete list in one
operation.  No `libc` calls are required; `std::fs` is sufficient.

The test verifies that the header line (always present even when no queues
exist) contains the string `"key"`, confirming that the kernel has the
`/proc/sysvipc/msg` interface enabled (it requires `CONFIG_SYSVIPC=y`).

**`libc` usage:** none — `/proc/sysvipc/msg` is read entirely through
`std::fs::read_to_string`.

---

### `svmsg_file_server` — [`src/bin/svmsg_file_server.rs`](src/bin/svmsg_file_server.rs)

**TLPI §46.8** | C source: [`svmsg_file_server.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_file_server.c.html)

A concurrent file-content server that communicates exclusively over System V
message queues.  This binary demonstrates a complete IPC protocol built on
typed messages.

**Protocol:**

- The server creates a well-known queue at key `0x1aaaaaa1` with
  `IPC_CREAT | IPC_EXCL`.
- Each client sends a `RequestMsg` (`mtype=1`) containing its private
  `client_id` (an `msqid`) and the pathname of the file it wants.
- The server receives requests with `msgtyp=0` (any type, FIFO order).
- For each request the server calls `libc::fork()`.  The child reads the
  file and sends the content back on the client's private queue as one or
  more `RESP_MT_DATA` messages (each carrying up to 8192 bytes), followed
  by a zero-length `RESP_MT_END` sentinel.  On error the child sends a
  `RESP_MT_FAILURE` message with a text description.
- The child exits via `libc::_exit(0)` to avoid flushing the parent's stdio
  buffers — a mandatory safety rule after `fork` in the presence of buffered
  I/O.

**Message type constants** encode the response protocol in the `mtype` field
itself, avoiding a separate discriminant field in the data portion:

| Constant | Value | Meaning |
|---|---|---|
| `RESP_MT_FAILURE` | `1` | Error; data contains a UTF-8 error string |
| `RESP_MT_DATA` | `2` | File content chunk |
| `RESP_MT_END` | `3` | End-of-file sentinel; data is empty |

`#[repr(C)]` structs `RequestMsg` and `ResponseMsg` match the C ABI layout
assumed by the client; the `mtype` field must be the first `c_long` in the
struct.

**`libc` usage:**

- `libc::msgget(SERVER_KEY, IPC_CREAT | IPC_EXCL | 0o666)` — creates the
  server's well-known queue; fails with `EEXIST` if a previous server did
  not clean up.
- `libc::msgrcv(server_id, ptr, REQ_MSG_SIZE, 0, 0)` — blocks until any
  client request arrives; `msgtyp=0` means first-in, first-out regardless
  of type.
- `libc::msgsnd(client_id, ptr, len, 0)` — sends a response chunk directly
  to the client's private queue; the client supplied this `msqid` in the
  request.
- `libc::fork()` — creates a child to serve each request concurrently without
  blocking the server accept loop; no threads are used so the `libc`
  raw fork is required.
- `libc::_exit(0)` — terminates the child without running `atexit` handlers
  or flushing C stdio buffers that belong to the parent's address space.
- `libc::msgctl(server_id, IPC_RMID, null_mut())` — removes the server queue
  on exit; without this the queue persists in the kernel until the system
  reboots or it is removed manually.
- `libc::PATH_MAX` — kernel-defined constant for maximum pathname length,
  used to size the `pathname` field of `RequestMsg`.

---

### `svmsg_file_client` — [`src/bin/svmsg_file_client.rs`](src/bin/svmsg_file_client.rs)

**TLPI §46.9** | C source: [`svmsg_file_client.c`](https://man7.org/tlpi/code/online/dist/svmsg/svmsg_file_client.c.html)

The client side of the file-serving protocol.  It demonstrates how an
`IPC_PRIVATE` queue provides a secure, per-process reply channel without
requiring any coordination on queue names.

**Operation:**

1. Looks up the server's well-known queue by key `0x1aaaaaa1` using
   `msgget` with `flags = S_IWUSR` (write permission only, since the client
   only sends to the server queue).
2. Creates its own private reply queue with `IPC_PRIVATE` so the server can
   direct responses back without any name collision risk.
3. Builds a `RequestMsg` embedding the client's own `msqid` as `client_id`
   and the requested pathname, then sends it with `msgsnd`.
4. Loops on `msgrcv` with `msgtyp=0` (accept any type FIFO) reading
   responses until `RESP_MT_END` arrives, writing `RESP_MT_DATA` chunks to
   stdout and bailing on `RESP_MT_FAILURE`.
5. Removes its private queue with `msgctl(IPC_RMID)` before exiting.

The use of `IPC_PRIVATE` for the reply queue means that even if the server
or other clients crash, the private queue is not accidentally reused; it
belongs solely to this process for its lifetime.

**`libc` usage:**

- `libc::msgget(SERVER_KEY, S_IWUSR as i32)` — opens the existing server
  queue without creating it; `flags` contains only permission bits (no
  `IPC_CREAT`) to ensure `ENOENT` is returned if the server is not running.
  The explicit `i32::try_from(libc::S_IWUSR)` cast handles the `u32`→`i32`
  conversion safely.
- `libc::msgget(IPC_PRIVATE, S_IRUSR | 0o060)` — creates the private reply
  queue; `IPC_PRIVATE` guarantees a fresh queue even if the numeric key space
  wraps.
- `libc::msgsnd(server_id, ptr, REQ_MSG_SIZE, 0)` — sends the request to the
  server; `REQ_MSG_SIZE` covers only the `client_id` + `pathname` data
  portion, not `mtype`.
- `libc::msgrcv(client_id, ptr, RESP_MSG_SIZE, 0, 0)` — receives any response
  message; `msgtyp=0` processes them in arrival order.
- `libc::msgctl(client_id, IPC_RMID, null_mut())` — explicit cleanup of the
  private queue; omitting this leaks the IPC object until reboot.
- `libc::PATH_MAX` — maximum pathname length constant used for the
  `pathname` buffer in `RequestMsg`.
- `libc::c_long`, `libc::c_int`, `libc::key_t` — platform-correct integer
  types required by the SysV IPC ABI.

---

## Running the examples

```bash
# Create a queue (prints the msqid, e.g. 0)
cargo run -p svmsg --bin svmsg_create -- -c 600

# Send a message of type 1
cargo run -p svmsg --bin svmsg_send -- 0 1 "hello world"

# Send a message of type 2
cargo run -p svmsg --bin svmsg_send -- 0 2 "second message"

# Receive the message with the lowest type ≤ 3 (gets type 1 first)
cargo run -p svmsg --bin svmsg_receive -- -t -3 0

# Receive any message (type 0 = FIFO)
cargo run -p svmsg --bin svmsg_receive -- 0

# Inspect queue metadata
cargo run -p svmsg --bin svmsg_info -- 0

# Change queue capacity (bytes)
cargo run -p svmsg --bin svmsg_chqbytes -- 0 32768

# List all queues on the system
cargo run -p svmsg --bin svmsg_ls

# Remove a queue
cargo run -p svmsg --bin svmsg_rm -- 0

# Run the file server (background), then query a file
cargo run -p svmsg --bin svmsg_file_server &
cargo run -p svmsg --bin svmsg_file_client -- /etc/hostname
```

## Tests

```bash
cargo nextest run -p svmsg
```

Most tests use `IPC_PRIVATE` queues and clean up after themselves.  The
`test_remove_queue_destroys_queue` test in `svmsg_rm` is marked
`#[ignore]` and requires:

```bash
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p svmsg --include-ignored
```
