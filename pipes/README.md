# pipes — Pipes and FIFOs (TLPI §44)

Anonymous pipes (`pipe(2)`) provide unidirectional IPC between related processes via a
kernel ring buffer (default capacity 65,536 bytes on Linux). The `PIPE_BUF` constant
(4,096 bytes on Linux) is the atomicity boundary: writes of `PIPE_BUF` bytes or fewer are
guaranteed to be written atomically without interleaving from other writers. Writes larger
than `PIPE_BUF` may be split across multiple `write(2)` calls by the kernel. A `read(2)`
on an empty pipe blocks until data arrives or all write-end file descriptors are closed
(EOF). A `write(2)` to a pipe with no readers delivers `SIGPIPE` to the writer; if
`SIGPIPE` is ignored the call returns `EPIPE`. Named pipes — FIFOs — extend the pipe model
to unrelated processes by giving the pipe a filesystem path via `mkfifo(3)`. An `open(2)`
on a FIFO blocks until the other end is opened, providing an inherent synchronisation
rendezvous. `O_NONBLOCK` on either `pipe2(2)` or FIFO `open(2)` converts blocking
behaviour to `EAGAIN` returns.

TLPI reference: Chapter 44 (§44).  
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>  
Book home page: <https://man7.org/tlpi/>

---

## Binaries

### `simple_pipe` — [`src/bin/simple_pipe.rs`](src/bin/simple_pipe.rs)

**TLPI §44.2** | C source: [`pipes/simple_pipe.c`](https://man7.org/tlpi/code/online/dist/pipes/pipes/simple_pipe.c.html)

Demonstrates the canonical anonymous-pipe parent-to-child message pattern. `pipe(2)` is
called before `fork(2)`, producing two file descriptors that share a single kernel ring
buffer. After `fork(2)` both ends are duplicated into the child. Each process immediately
closes the end it will not use: the parent closes the read end, and the child closes the
write end. This is not merely housekeeping — a stale write-end reference in the child
would prevent `read(2)` from ever returning 0 (EOF), causing the child to block
indefinitely even after the parent has finished writing. The parent writes the CLI
argument into the write end and then drops the `File` wrapper, which closes the fd and
sends EOF to the child. The child drains the read end with `read_to_end` and prints the
result.

`libc::_exit` is used in the child (rather than Rust's normal `std::process::exit`) to
bypass `atexit(3)` handlers and `stdio` buffer flushing, which could corrupt the parent's
I/O state if they ran in the forked address space.

**Crate usage:**

- `rustix::pipe::pipe()` — calls `pipe2(2)` (with no extra flags) to create the kernel
  ring buffer and return a pair of owned `OwnedFd` handles. Using `rustix` here avoids
  manual `libc::pipe` and the associated raw-array initialisation boilerplate.
- `nix::unistd::fork()` / `nix::sys::wait::wait()` — typed wrappers around `fork(2)` and
  `wait(2)` that return a `ForkResult` enum, eliminating the ambiguity of checking whether
  the raw return value is 0 (child), positive (parent), or −1 (error).
- `libc::close()` — raw `close(2)` used when fd cleanup is needed in the error and child
  paths before Rust's destructors would run. Also `libc::_exit()` in the child to avoid
  running parent-owned `atexit` handlers.
- `std::fs::File::from_raw_fd` / `IntoRawFd` — bridges `rustix` owned fds into the
  standard `Read`/`Write` I/O traits so that `read_to_end` and `write_all` can be used
  without duplicating the fd.

---

### `pipe_sync` — [`src/bin/pipe_sync.rs`](src/bin/pipe_sync.rs)

**TLPI §44.3** | C source: [`pipes/pipe_sync.c`](https://man7.org/tlpi/code/online/dist/pipes/pipes/pipe_sync.c.html)

Shows how to use pipe EOF as a lightweight process-synchronisation barrier. The parent
opens a single pipe before spawning N children. Every child inherits both ends of the pipe.
None of the children write any data; they simply sleep for a specified duration and then
exit. When a child exits, the kernel closes all its file descriptors including its copy of
the write end. Once every child has exited, all write-end copies have been closed, and the
parent's blocking `read(2)` on the read end returns 0 — EOF — signalling that every child
is done. This avoids `waitpid(2)` polling loops and requires no shared memory or signals.

The critical step is that the parent must drop its own write-end fd (`drop(write_fd)`)
before blocking on `read`. If the parent held the write end open, the reference count on
the write side would never reach zero and EOF would never be delivered regardless of how
many children exited.

**Crate usage:**

- `rustix::pipe::pipe()` — creates the synchronisation pipe; the returned `OwnedFd` for
  the write end is held by the parent and then explicitly `drop`ped to release the
  write-end reference before the barrier read.
- `nix::unistd::fork()` — typed `fork(2)` wrapper; each iteration of the child-spawn loop
  calls `fork()` once and the child path calls `libc::_exit` to avoid Rust teardown in the
  forked process.
- `libc::_exit()` — in each child, bypasses Rust's drop-and-flush teardown so the child's
  write-end copy is closed by the kernel when the OS reclaims the process, not by any Rust
  destructor.
- `std::fs::File::from(read_fd)` — converts the `OwnedFd` into a `File` to use the
  standard `Read` trait for the blocking EOF read.

---

### `pipe_ls_wc` — [`src/bin/pipe_ls_wc.rs`](src/bin/pipe_ls_wc.rs)

**TLPI §44.4** | C source: [`pipes/pipe_ls_wc.c`](https://man7.org/tlpi/code/online/dist/pipes/pipes/pipe_ls_wc.c.html)

Replicates the shell pipeline `ls | wc -l` entirely in user space without calling
`pipe(2)` or `dup2(2)` directly. The shell's `|` operator is internally implemented as
`pipe(2)` + `fork(2)` + `dup2(2)`: the write end of the pipe is `dup2`'d onto the first
child's stdout (fd 1) and the read end onto the second child's stdin (fd 0). Rust's
`std::process::Command` exposes the same mechanism through `Stdio::piped()` and by
accepting a `ChildStdout` directly as another command's stdin, delegating all `dup2` calls
to the runtime's process-spawning machinery.

`ls.stdout.take()` is called before spawning `wc` because `Command::stdin` consumes
ownership of the `ChildStdout`; `take()` moves it out of the `Child` struct so both the
`ls` handle and the `wc` stdin can coexist. `wc.wait()` is implicit inside `.output()`,
but `ls.wait()` must be called explicitly to reap the `ls` child and avoid a zombie.

**Crate usage:**

- `std::process::Command` — the entire program uses only the standard library. `Stdio::piped()`
  on `ls`'s stdout causes the runtime to call `pipe(2)` and wire the write end to `ls`'s
  fd 1. Passing the resulting `ChildStdout` as `wc`'s stdin causes the runtime to wire the
  read end to `wc`'s fd 0 via `dup2(2)`, exactly mirroring the kernel-level operations
  described in TLPI §44.4.

---

### `change_case` — [`src/bin/change_case.rs`](src/bin/change_case.rs)

**TLPI §44 exercise** | C source: (exercise — no direct C listing)

Demonstrates bidirectional communication between a parent and a child using two anonymous
pipes. A single pipe is strictly unidirectional (one read end, one write end), so two
pipes are required to create a full-duplex channel: one pipe carries data from parent to
child ("outbound") and a second carries data from child to parent ("inbound"). After
`fork(2)` each process closes the two ends it does not own, leaving exactly one writer and
one reader per pipe, which is necessary for correct EOF semantics on both channels.

The parent reads up to 100 bytes at a time from its stdin, writes them to the outbound
pipe, then reads the transformed result from the inbound pipe and writes it to stdout. The
child reads from the outbound pipe, converts each byte to ASCII uppercase using an iterator
map, and writes the result to the inbound pipe. The 100-byte chunk size ensures that each
write is well below `PIPE_BUF` (4,096 bytes), making each round-trip atomic at the kernel
level and preventing deadlock from both sides blocking on full buffers simultaneously.

**Crate usage:**

- `rustix::pipe::pipe()` — called twice to create the two directional channels. Each call
  returns a typed `(OwnedFd, OwnedFd)` pair; the fds are immediately converted to raw
  `i32` values with `into_raw_fd()` so they can be closed selectively in both the parent
  and child after `fork(2)`.
- `nix::unistd::fork()` — typed `fork(2)` returning `ForkResult`; the child and parent
  paths close their respective unused pipe ends before entering their I/O loops.
- `libc::close()` — used to close the four pipe ends that are unused in each process. Raw
  `libc::close` is used here because the fds have been moved out of Rust's ownership model
  via `into_raw_fd()` and must be closed manually to avoid leaking the kernel file-table
  slots.
- `libc::_exit()` — in the child, avoids running Rust's global destructors and `stdio`
  buffer flushes in the forked address space.
- `std::fs::File::from_raw_fd` — reconstitutes owned `File` handles from the raw fds in
  each process so that the standard `Read`/`Write` I/O traits can be used for the pipe I/O
  loops.

---

### `popen_glob` — [`src/bin/popen_glob.rs`](src/bin/popen_glob.rs)

**TLPI §44.5** | C source: [`pipes/popen_glob.c`](https://man7.org/tlpi/code/online/dist/pipes/pipes/popen_glob.c.html)

Illustrates the `popen(3)` pattern: running a shell command and reading its output through
a pipe. Rust's `std::process::Command` is the idiomatic equivalent of `popen(3)`. The
example accepts glob patterns interactively from stdin and runs `ls -d <pattern>` via
`sh -c`, since `execve(2)` itself performs no glob expansion — wildcard interpretation is
a shell feature. The program implements a hand-rolled allowlist validator (alphanumerics
plus `_*?[^-.`) before passing the pattern to the shell, mirroring the shell-injection
defence in the original TLPI C example.

The output of `Command::output()` is collected in full before processing (equivalent to
reading until `pclose(3)` returns), and the shell exit status is surfaced as a hex value
mirroring the C `pclose()` return convention. `sh -c` invocations internally perform
`pipe(2)` + `fork(2)` + `execve(2)` inside the runtime's process-spawning machinery.

**Crate usage:**

- `std::process::Command` — no external crates are needed; `Command::new("sh").args(["-c",
  &cmd]).output()` encapsulates the full `pipe(2)` + `fork(2)` + `execve(2)` +
  `waitpid(2)` sequence that `popen(3)` / `pclose(3)` performs in libc.

---

### `fifo_seqnum_server` — [`src/bin/fifo_seqnum_server.rs`](src/bin/fifo_seqnum_server.rs)

**TLPI §44.7** | C source: [`pipes/fifo_seqnum_server.c`](https://man7.org/tlpi/code/online/dist/pipes/pipes/fifo_seqnum_server.c.html)

Implements the server side of a FIFO-based client/server protocol that dispenses
monotonically-increasing sequence numbers. The server creates a well-known FIFO at
`/tmp/seqnum_sv` (mode 0620) using `mkfifo(3)`, which creates a special filesystem inode
of type `S_IFIFO`. Any process with access to that path can open it and participate.

Two aspects of FIFO semantics are exploited deliberately:

1. **Blocking open rendezvous.** `open(2)` on a FIFO with `O_RDONLY` blocks until at
   least one writer opens the same path. This means the server's `open` call acts as a
   natural wait for the first client, requiring no `sleep` or polling.

2. **Dummy write-end fd.** After opening the server FIFO for reading, the server opens it
   again for writing and holds that file descriptor as `_dummy_wr` for the lifetime of the
   process. Without this, when the last client disconnects and closes its write end, the
   kernel would see zero remaining writers and deliver EOF on the read end, terminating the
   server's read loop prematurely. The dummy fd keeps the write-end reference count above
   zero permanently.

Each client sends an 8-byte native-endian message `[pid: i32, seq_len: i32]` on the
server FIFO. The server uses `read_exact` to consume exactly 8 bytes per request (relying
on `PIPE_BUF` atomicity for messages this small). The server then opens the client's
private FIFO `/tmp/seqnum_cl.<pid>` for writing and sends back the current sequence
number. `SIGPIPE` is ignored at startup so that a client disconnect during the server's
write returns `EPIPE` instead of killing the server.

**Crate usage:**

- `nix::unistd::mkfifo(path, Mode)` — wraps `mkfifo(3)` to create a FIFO inode in the
  filesystem. The `Mode::from_bits_truncate(0o620)` sets the file permissions to
  owner-rw, group-w (matching the TLPI example). `nix::errno::Errno::EEXIST` is checked
  to allow re-use of an existing FIFO from a prior run.
- `nix::sys::signal::signal(Signal::SIGPIPE, SigHandler::SigIgn)` — installs `SIG_IGN` for
  `SIGPIPE` so that writing to a FIFO whose read end has closed returns `EPIPE` rather than
  delivering the default signal action (process termination).
- `std::fs::OpenOptions` — `open(2)` on the FIFO path; the blocking rendezvous semantics
  are provided by the kernel for any `open(2)` on a FIFO without `O_NONBLOCK`.
- `std::io::Read::read_exact` / `std::io::Write::write_all` — framed I/O over the FIFO
  file handles for the fixed-size 8-byte request and 4-byte response messages.

---

### `fifo_seqnum_client` — [`src/bin/fifo_seqnum_client.rs`](src/bin/fifo_seqnum_client.rs)

**TLPI §44.8** | C source: [`pipes/fifo_seqnum_client.c`](https://man7.org/tlpi/code/online/dist/pipes/pipes/fifo_seqnum_client.c.html)

Implements the client side of the sequence-number protocol. The client first creates its
own reply FIFO at `/tmp/seqnum_cl.<pid>` before sending any request. Creating the reply
FIFO first is critical: it eliminates a TOCTOU race where the server could attempt to open
the client FIFO before the client has created it. The PID-derived name is unique per
running client instance (two concurrent clients will never collide).

Opening the server FIFO for writing (`O_WRONLY`) blocks until the server opens it for
reading, providing an implicit synchronisation barrier: if the server is not yet running,
the client waits rather than returning an error. The request is serialised as an 8-byte
native-endian struct `[pid: i32, seq_len: i32]` and written atomically (8 bytes ≪
`PIPE_BUF`). After writing, the client closes the server write fd (`drop(server_wr)`) to
signal request completion, then blocks on `open(2)` of its own FIFO for reading — which
blocks until the server opens it for writing, again providing synchronisation with no
explicit wait. The 4-byte response is read with `read_exact` and printed as a decimal
integer. The client FIFO is removed with `remove_file` on exit for cleanup.

**Crate usage:**

- `nix::unistd::mkfifo(path, Mode)` — creates the per-client reply FIFO with mode 0600
  (owner read/write only). `nix::errno::Errno::EEXIST` is checked so that a leftover FIFO
  from a prior crash does not abort the client.
- `std::fs::File::options()` — `open(2)` on both the server FIFO (for writing) and the
  client FIFO (for reading); both calls exploit FIFO blocking-open semantics to
  synchronise with the server without any explicit `sleep` or signal.
- `std::io::Write::write_all` / `std::io::Read::read_exact` — framed I/O for the fixed
  8-byte request and 4-byte response. The request fits within `PIPE_BUF` so the write is
  atomic and cannot be interleaved with requests from other clients sharing the server FIFO.

---

## Key concepts summary

| Concept | Where demonstrated |
|---|---|
| `pipe(2)` ring-buffer creation | `simple_pipe`, `pipe_sync`, `change_case` |
| Closing unused pipe ends after `fork(2)` | `simple_pipe`, `change_case` |
| EOF-as-barrier synchronisation | `pipe_sync` |
| `dup2(2)` fd wiring (via stdlib) | `pipe_ls_wc` |
| Bidirectional two-pipe channel | `change_case` |
| `popen(3)` / shell glob expansion | `popen_glob` |
| `mkfifo(3)` named pipe creation | `fifo_seqnum_server`, `fifo_seqnum_client` |
| FIFO blocking-open rendezvous | `fifo_seqnum_server`, `fifo_seqnum_client` |
| Dummy write-end fd to suppress FIFO EOF | `fifo_seqnum_server` |
| SIGPIPE / EPIPE handling | `fifo_seqnum_server` |
| `PIPE_BUF` atomicity for small writes | `change_case`, `fifo_seqnum_client` |
| TOCTOU-safe client FIFO creation ordering | `fifo_seqnum_client` |
