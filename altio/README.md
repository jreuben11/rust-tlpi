# altio — Multiplexed and Alternative I/O (TLPI §63)

Rust ports of the Chapter 63 example programs from *The Linux Programming Interface* (Kerrisk, 2010).  These programs demonstrate the full spectrum of Linux I/O multiplexing mechanisms: the legacy `select(2)` and POSIX `poll(2)` APIs, the scalable Linux-specific `epoll(7)` family (`epoll_create1`, `epoll_ctl`, `epoll_wait`), signal-driven I/O via `O_ASYNC`/`SIGIO`, and the self-pipe technique for safely mixing signals with `select`.

Key concepts covered:

- `select(2)` — three `fd_set` bitmasks, `FD_SETSIZE` (1024 fd) ceiling, timeout handling, in-place result modification.
- `poll(2)` / `ppoll(2)` — `pollfd` array, `POLLIN`/`POLLOUT`/`POLLERR`/`POLLHUP` event flags, no fd-count limit.
- `epoll(7)` — `epoll_create1`, `epoll_ctl` (`EPOLL_CTL_ADD`/`MOD`/`DEL`), `epoll_wait`; level-triggered (LT) vs edge-triggered (`EPOLLET`) delivery; `EPOLLEXCLUSIVE` (Linux 4.5) to avoid thundering-herd wakeups; `EPOLLONESHOT` for single-shot fd monitoring.
- Signal-driven I/O — `F_SETOWN`, `O_ASYNC`, `SIGIO`/`SIGPOLL`; async-signal-safe `AtomicBool` flag.
- Self-pipe trick — eliminating the signal/select race by turning signal delivery into a pipe event.
- SysV MQ bridge — wrapping non-fd kernel objects (`msgrcv`) behind a per-child pipe so `select` can monitor them.

TLPI reference: Chapter 63 (§63).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
Book homepage: <https://man7.org/tlpi/>

---

## Binaries

### `t_select` — [`src/bin/t_select.rs`](src/bin/t_select.rs)

**TLPI §63.1** | C source: [`t_select.c`](https://man7.org/tlpi/code/online/dist/altio/t_select.c.html)

Demonstrates `select(2)` — the original POSIX I/O multiplexing primitive — by accepting fd numbers with `r`/`w` suffixes on the command line, constructing `FdSet` bitmasks, and calling `select` once.

`select` takes three *bitmask* `fd_sets` (read, write, except) and an optional `timeval` timeout.  On return the kernel has cleared all bits except those belonging to ready fds, so the caller must rebuild the sets before each subsequent call.  The `nfds` argument must equal `max(fd) + 1`; the kernel only inspects bits in the range `[0, nfds)`.

On Linux, `select` decrements the `timeval` struct to reflect the remaining time when it returns early (a ready fd was found).  The program exploits this to show how many seconds were left, matching the C original.

**`FD_SETSIZE` limitation.**  `fd_set` is a fixed 1024-bit array at the libc level.  Any fd ≥ 1024 silently overwrites adjacent memory in C; the Rust implementation rejects such fds explicitly with `bail!`.

**Usage:**
```
t_select {timeout|-} fd-num[rw]...
# Example: t_select 5 0r 1w   (5-second timeout; watch fd 0 for read, fd 1 for write)
# Example: t_select - 0r       (infinite timeout; block until stdin is readable)
```

**Crate usage:**
- `nix::sys::select::select` — wraps `select(2)`; takes `Option<&mut timeval>` so `None` produces a NULL pointer (infinite timeout), and `Some(&mut tv)` passes the struct by mutable pointer so the kernel can decrement it.
- `nix::sys::select::FdSet` — a safe wrapper around the C `fd_set` bitmask; `insert`, `remove`, and `contains` map to `FD_SET`, `FD_CLR`, and `FD_ISSET`.
- `nix::sys::time::TimeVal` / `TimeValLike` — typed wrapper around `struct timeval`; `TimeVal::seconds(n)` constructs a whole-second timeout, and `tv_sec()`/`tv_usec()` read back the (possibly decremented) value.
- `std::os::fd::BorrowedFd::borrow_raw` — constructs a non-owning fd reference from a raw `i32` so `FdSet::insert` can accept it without transferring ownership.

---

### `poll_pipes` — [`src/bin/poll_pipes.rs`](src/bin/poll_pipes.rs)

**TLPI §63.2** | C source: [`poll_pipes.c`](https://man7.org/tlpi/code/online/dist/altio/poll_pipes.c.html)

Demonstrates `poll(2)` by creating `N` pipes, writing to a random subset, and then calling `poll` with a zero timeout to check which read ends are immediately ready.

`poll` accepts a flat array of `pollfd` structs — each carrying both the desired events (`events`) and a kernel-written result (`revents`) — rather than rebuilding three bitmask sets like `select`.  This removes the `FD_SETSIZE` (1024) ceiling and the `O(nfds)` bitmask scan.  A zero timeout makes `poll` non-blocking: it returns immediately with only the currently-ready fds marked.

POSIX guarantees that a `write` of up to `PIPE_BUF` bytes (4096 on Linux) to a pipe is atomic and will not interleave with other writes.  A single-byte write is therefore sufficient to make the read end `POLLIN`-ready.

**Usage:**
```
poll_pipes num-pipes [num-writes]
# Example: poll_pipes 10 3   (create 10 pipes, write to 3 random ones, poll all)
```

**Crate usage:**
- `rustix::event::poll` — wraps `poll(2)`; takes `&mut [PollFd]` and an optional `&Timespec`; `None` means block indefinitely, `Some(&zero)` produces a zero-timeout non-blocking check.
- `rustix::event::PollFd` — borrows an `AsFd` reference plus a `PollFlags` interest mask; `revents()` returns the kernel-filled result flags after the call.
- `rustix::event::PollFlags` — typed bitflags for `POLLIN`, `POLLOUT`, `POLLERR`, `POLLHUP`, etc.
- `rustix::pipe::pipe` — wraps `pipe(2)`; returns `(OwnedFd, OwnedFd)` for the read and write ends respectively.
- `rustix::io::write` — wraps `write(2)`; used to place a single `"a"` byte in each selected pipe, making its read end readable.
- `rustix::time::Timespec` — used to construct a zero-value `struct timespec` for the non-blocking `poll` call.

---

### `epoll_input` — [`src/bin/epoll_input.rs`](src/bin/epoll_input.rs)

**TLPI §63.5** | C source: [`epoll_input.c`](https://man7.org/tlpi/code/online/dist/altio/epoll_input.c.html)

Demonstrates the three fundamental `epoll` syscalls by opening a set of files, registering them with an epoll instance, and running an event loop that drains each file as it becomes readable.

Unlike `poll`, epoll maintains the interest list **in the kernel**.  `epoll_wait` therefore only returns the fds that are actually ready, not the entire monitored set; this is an `O(ready)` operation rather than `O(monitored)`.  The user-data field of each `epoll_event` stores the raw fd number, avoiding a reverse-lookup map on the hot path.

**Automatic deregistration.**  When a file descriptor is closed, the kernel automatically removes it from every epoll interest list that contained it.  Explicit `EPOLL_CTL_DEL` before `close` is therefore not required (though safe to do).

**EOF vs EPOLLHUP on regular files.**  Regular files never report `EPOLLHUP`; that flag is reserved for pipes and sockets whose peer has closed.  End-of-file on a regular file is detected only when `read(2)` returns 0.

**nix 0.29 `Epoll::wait` array pitfall (documented here as a known constraint).**
`nix::sys::epoll::Epoll::wait` uses `events.len()` as the `maxevents` argument to the underlying `epoll_wait(2)` syscall.  A `Vec` created with `Vec::with_capacity(N)` has `len() == 0`, which causes `EINVAL`.  This program correctly uses a pre-initialised fixed-size array `[EpollEvent::empty(); MAX_EVENTS]`, then slices `&events[..n]` to iterate only over the `n` events the kernel filled in.

**Usage:**
```
epoll_input file...
# Example: epoll_input /dev/stdin /tmp/log.txt
```

**Crate usage:**
- `nix::sys::epoll::Epoll::new(EpollCreateFlags::empty())` — calls `epoll_create1(0)`; returns a file-descriptor-backed `Epoll` struct that closes itself on drop.
- `nix::sys::epoll::Epoll::add(&file, EpollEvent)` — calls `epoll_ctl(EPOLL_CTL_ADD)` to register a file descriptor in the interest list.
- `nix::sys::epoll::EpollEvent::new(EpollFlags, u64)` — constructs a `struct epoll_event` with the event mask and a 64-bit user-data value (here: the raw fd number cast via `u64::from(fd.unsigned_abs())`).
- `nix::sys::epoll::EpollFlags` — `EPOLLIN`, `EPOLLHUP`, `EPOLLERR`, and friends; checked on the `ev.events()` result after each `wait` call.
- `nix::sys::epoll::Epoll::wait(&mut events, EpollTimeout::NONE)` — calls `epoll_wait(2)`; blocks until at least one fd is ready; returns the count of filled-in events.
- `std::fs::File::read` — standard Rust I/O; `n == 0` signals EOF (for regular files).

---

### `epoll_flags_fork` — [`src/bin/epoll_flags_fork.rs`](src/bin/epoll_flags_fork.rs)

**TLPI §63 supplement** | C source: [`epoll_flags_fork.c`](https://man7.org/tlpi/code/online/dist/altio/epoll_flags_fork.c.html)

Lets you experiment with all four epoll delivery modes — level-triggered (default), `EPOLLET`, `EPOLLEXCLUSIVE`, and `EPOLLONESHOT` — across multiple forked children, with or without a shared epoll file descriptor.

**Level-triggered (LT).**  Default mode.  `epoll_wait` wakes all processes or threads that are blocked on the same epoll fd whenever the monitored fd has data.  This produces "thundering herd" wakeups: all `N` children run, but only one will successfully consume the data.

**Edge-triggered (`EPOLLET`).**  Fires once per *state transition* (buffer goes from empty to non-empty).  Subsequent `epoll_wait` calls will not re-fire until the application drains the fd to `EAGAIN` and new data arrives.  This requires careful draining logic to avoid lost events.

**`EPOLLEXCLUSIVE` (Linux 4.5+).**  When multiple waiters share an epoll fd, `EPOLLEXCLUSIVE` ensures exactly one waiter is woken per event, distributing load across workers without starving any.  This flag was added specifically to address the thundering-herd problem.

**`EPOLLONESHOT`.**  After one event the fd is silently disarmed in the epoll interest list.  It must be re-armed via `epoll_ctl(EPOLL_CTL_MOD)` to receive further events.  Useful when a worker thread needs exclusive access to the fd without races.

**Shared vs per-child epoll fd.**  With `-s`, one epoll fd is created before `fork`; all children inherit the same `struct file` pointer in the kernel, so they share the interest list.  Without `-s`, each child creates its own epoll fd and registers the FIFO independently.

**`libc::_exit` after fork.**  The child processes call `libc::_exit(EXIT_SUCCESS)` rather than Rust's `std::process::exit`.  `_exit(2)` terminates the process without running atexit handlers or flushing stdio buffers, which is mandatory after `fork` to avoid double-flushing the parent's buffered output.

**Usage:**
```
epoll_flags_fork [-eloprsx] <FIFO> <num-children>
  -s  create one shared epoll FD before forking
  -e  add EPOLLET (edge-triggered)
  -x  add EPOLLEXCLUSIVE
  -o  add EPOLLONESHOT
  -p  each child opens the FIFO individually after fork
  -r  each child reads data after epoll_wait returns
  -l  children loop (call epoll_wait repeatedly)
# Example: mkfifo /tmp/ep_fifo && epoll_flags_fork -sex /tmp/ep_fifo 4
```

**Crate usage:**
- `nix::sys::epoll::Epoll` — `new`, `add`, `wait` as described in `epoll_input`.
- `nix::sys::epoll::EpollFlags::EPOLLET` — switches the registered fd to edge-triggered delivery.
- `nix::sys::epoll::EpollFlags::EPOLLEXCLUSIVE` — wakes exactly one waiter per event (Linux 4.5+).
- `nix::sys::epoll::EpollFlags::EPOLLONESHOT` — disarms the fd after one event; must be re-armed with `EPOLL_CTL_MOD`.
- `nix::unistd::fork` / `nix::unistd::ForkResult` — wraps `fork(2)`; the safe interface returns an enum discriminating `Parent { child: Pid }` from `Child`.
- `nix::sys::wait::wait` — wraps `wait(2)` in the parent to reap all children and prevent zombies.
- `rustix::fs::open` with `OFlags::RDONLY | OFlags::NONBLOCK` — opens the FIFO without blocking; a plain `O_RDONLY` open blocks until a writer also opens the FIFO.
- `rustix::io::read` — used in children when `-r` is active to drain data from the FIFO after waking from `epoll_wait`.
- `libc::_exit` — direct call to `_exit(2)` to terminate child processes cleanly after `fork` without running Rust's or libc's cleanup handlers.

---

### `multithread_epoll_wait` — [`src/bin/multithread_epoll_wait.rs`](src/bin/multithread_epoll_wait.rs)

**TLPI §63 supplement** | C source: (no direct C equivalent; illustrates §63.4.5 threading behaviour)

Demonstrates the thundering-herd problem and its `EPOLLET` solution by spawning `NUM_THREADS` (5) threads that all block on the same shared `Arc<Epoll>`, then writing one byte to a pipe.

In **level-triggered mode** (default) all 5 threads wake simultaneously because the pipe's read buffer still contains data after each returns from `epoll_wait`.  In **edge-triggered mode** (`EPOLLET`, enabled by passing any argument) only one thread is woken per rising-edge transition — from zero bytes in the buffer to one byte.

The epoll fd is wrapped in `Arc<Epoll>` and cloned into each thread.  The kernel's internal interest-list spinlock ensures concurrent `epoll_wait` calls are safe without any user-space locking.

**Intentional `Vec` pitfall (documented as a teaching example).**  The thread closures allocate `Vec::with_capacity(MAX_EVENTS)` (length = 0).  This passes `maxevents = 0` to the kernel, which normally returns `EINVAL`.  The comment in the source explains this deliberately matches the C demo; in production code the correct pattern is `[EpollEvent::empty(); N]` (see `epoll_input` above).

**Usage:**
```
multithread_epoll_wait        # level-triggered: all 5 threads wake
multithread_epoll_wait x      # edge-triggered: only 1 thread wakes
```

**Crate usage:**
- `nix::sys::epoll::Epoll` wrapped in `Arc` — demonstrates that `Epoll` (an `OwnedFd` internally) can be shared across threads via `Arc`; the kernel manages concurrent access.
- `nix::sys::epoll::EpollFlags::EPOLLET` — edge-triggered flag; added to the event mask at registration time to change delivery semantics.
- `rustix::pipe::pipe` — creates the pipe whose read end is monitored; a single `rustix::io::write` of one byte triggers the event.
- `std::sync::Arc` — reference-counted ownership allowing the single `Epoll` handle to be shared across all spawned threads.
- `std::thread::spawn` — spawns OS threads; each thread calls `ep.wait` independently.

---

### `select_mq` — [`src/bin/select_mq.rs`](src/bin/select_mq.rs)

**TLPI §63 exercise** | C source: [`select_mq.c`](https://man7.org/tlpi/code/online/dist/altio/select_mq.c.html)

Demonstrates the classic workaround for monitoring non-fd kernel objects with `select`: a per-queue child process blocks on `msgrcv(2)`, serialises each message into a length-prefixed packet, and writes it to a shared pipe.  The parent uses `select` to wait on both `stdin` and the pipe read end simultaneously.

SysV message queues (`msgget`/`msgsnd`/`msgrcv`) are not file descriptors; they cannot be passed to `select`, `poll`, or `epoll`.  This bridge pattern generalises to any kernel object that lacks an fd interface (SysV semaphores, SysV shared memory, hardware event counters, etc.).

**Wire protocol.**  Each child serialises a received message into a fixed 16-byte header followed by a variable-length body:

```
[msqid: i32 LE][mlen: i32 LE][mtype: i64 LE][mtext: mlen bytes]
```

The total size is at most `HEADER_SIZE + MAX_MTEXT = 16 + 400 = 416` bytes, which is less than `PIPE_BUF` (4096 on Linux), so a single `write` is atomic and messages from multiple children cannot interleave.

**`FdSet` rebuild on every iteration.**  `select(2)` modifies the `fd_set` bitmasks in place (clearing bits for non-ready fds).  The `FdSet` must therefore be rebuilt at the top of every iteration of the select loop.

**`libc::msgrcv` — why libc is used here.**  SysV IPC (`msgget`, `msgsnd`, `msgrcv`, `msgctl`) is absent from both `nix` 0.29–0.31 and `rustix`; `libc` is the only stable wrapper.  `MsgBuf` is a `#[repr(C)]` struct with `mtype: c_long` as the first field, matching the kernel's `struct msgbuf` layout exactly.  `mtype = 0` requests any message type in FIFO order.

**Usage:**
```
select_mq msqid...
# Create queues first:
#   ipcmk -Q    (prints the msqid)
# Then send messages with msgsnd(1) or a custom sender.
```

**Crate usage:**
- `libc::msgrcv` — the only available wrapper for the `msgrcv(2)` syscall; takes a raw `*mut MsgBuf`, the maximum message text size, a `mtype` selector (`0` = any), and flags (`0` = block).  Returns the actual message text length or `-1` on error.
- `libc::_exit` — called in children after `msgrcv` fails to avoid running atexit handlers.
- `nix::sys::select::select` / `FdSet` — parent uses these to multiplex between `stdin` and the pipe read end; `FdSet` is rebuilt each iteration because `select` modifies it in place.
- `nix::unistd::fork` / `ForkResult` — one child is spawned per message queue.
- `rustix::pipe::pipe` — creates the single shared pipe; children write serialised packets, parent reads them.
- `rustix::io::write` — atomic pipe write in children (packet ≤ `PIPE_BUF`, so write is guaranteed not to interleave).
- `rustix::io::read` — parent reads the fixed-size header first, then the variable-length body.

---

### `self_pipe` — [`src/bin/self_pipe.rs`](src/bin/self_pipe.rs)

**TLPI §63.9** | C source: [`self_pipe.c`](https://man7.org/tlpi/code/online/dist/altio/self_pipe.c.html)

Implements the **self-pipe trick** to eliminate the race condition between signal delivery and `select(2)`.

**The race without self-pipe.**  Consider:
1. Main loop checks `sig_flag == 0` — no signal yet.
2. Signal arrives; handler sets `sig_flag = 1`.
3. Main loop calls `select` — but the signal has already fired.  `select` may block forever.

The self-pipe trick closes this window: the signal handler writes one byte to the write end of a pipe; the pipe's read end is included in the `select` fd set.  Because the write happens atomically in the kernel's signal-delivery path, the byte is always present in the pipe before `select` begins, so `select` returns immediately on the pipe fd.

**`O_NONBLOCK` on both pipe ends** prevents the signal handler from blocking (if the 64 KiB pipe buffer is full, the `write` returns `EAGAIN` which is silently ignored — the buffer already contains a byte, so `select` will still fire) and lets the drain loop in `main` exit cleanly on `EAGAIN` rather than blocking.

**`SA_RESTART`.** Installed on `SIGINT` so that other slow syscalls are automatically restarted after `SIGINT` delivery.  `select(2)` itself is not restartable (Linux ignores `SA_RESTART` for `select`); the loop explicitly handles `EINTR` by rebuilding the `FdSet` and retrying.

**Global raw fd.** `PIPE_WRITE_FD` is a `static mut i32` written once in `main` before the handler is installed.  The comment explains why this is free of data races: C-ABI signal handlers run in the same thread as `main` on Linux, and the write happens before the first possible delivery.

**Usage:**
```
self_pipe {timeout|-} fd...
# '-' means infinite timeout.
# Example: self_pipe - 0r    (watch stdin; press Ctrl-C to unblock via self-pipe)
```

**Crate usage:**
- `nix::sys::signal::sigaction` — installs `sigint_handler` with `SA_RESTART`; the `SigAction` builder avoids raw `struct sigaction` initialisation.
- `nix::sys::signal::SigHandler::Handler` — wraps the `extern "C" fn` pointer as a typed signal handler.
- `nix::sys::select::select` / `FdSet` — multiplex between the pipe read end and any caller-supplied fds; `EINTR` is caught and the loop retries.
- `nix::sys::time::TimeVal` — timeout struct; decremented by the kernel on return.
- `rustix::pipe::pipe` — creates the self-pipe pair.
- `rustix::fs::fcntl_getfl` / `fcntl_setfl` — `F_GETFL` / `F_SETFL` to add `OFlags::NONBLOCK` to both pipe ends.
- `rustix::io::write` — called inside the signal handler to deposit a wakeup byte; `EAGAIN` is silently discarded.
- `rustix::io::read` — used in the drain loop to empty the pipe after `select` returns.

---

### `demo_sigio` — [`src/bin/demo_sigio.rs`](src/bin/demo_sigio.rs)

**TLPI §63.3** | C source: [`demo_sigio.c`](https://man7.org/tlpi/code/online/dist/altio/demo_sigio.c.html) | Guardrail: `[C]` (requires interactive terminal)

Demonstrates **signal-driven I/O** (`O_ASYNC` + `SIGIO`) on `stdin`: the kernel sends `SIGIO` whenever input becomes available, so the main loop can perform other work and only service input when the signal fires.

**Three mandatory setup steps for signal-driven I/O:**

1. **Install a `SIGIO` handler** — here, the handler stores `true` into `GOT_SIGIO` (an `AtomicBool`).  Only async-signal-safe operations are used inside the handler.
2. **`F_SETOWN`** — tells the kernel which process (positive PID) or process group (negative PID) should receive `SIGIO`.  Without this the signal target is unspecified and delivery may be lost.
3. **`O_ASYNC | O_NONBLOCK` via `F_SETFL`** — `O_ASYNC` enables signal notification; `O_NONBLOCK` ensures that the drain read in `main` returns `EAGAIN` instead of blocking when the input buffer is empty.

**Terminal raw mode.**  The program disables `ICANON` (line buffering) and `ECHO` via `tcsetattr`, and disables `ICRNL` (CR-to-NL translation), so each keystroke is delivered to the process immediately without waiting for Enter.  The original `termios` struct is restored on exit.

**`O_ASYNC` and `F_SETOWN` are not in `rustix` or `nix`** (as documented in `CLAUDE.md`); raw `libc::fcntl` calls are required for both `F_SETOWN` and `F_SETFL` with `O_ASYNC`.  `libc::read` is used inside the drain loop (also not available in rustix/nix for stdin without additional wrapping).

**`AtomicBool` with `Ordering::Relaxed`.**  `Relaxed` ordering suffices here because no other shared data needs to be synchronised with the flag; the flag is only used to trigger a read, and the subsequent `libc::read` in `main` provides its own happens-before ordering with the kernel.

**Usage:**
```
demo_sigio
# (requires an interactive terminal; press '#' to exit)
```

**Crate usage:**
- `libc::fcntl(STDIN_FILENO, F_SETOWN, pid)` — sets the signal recipient to the current process; `O_ASYNC`/`F_SETOWN` are unavailable in `rustix` and `nix` (confirmed absent).
- `libc::fcntl(STDIN_FILENO, F_GETFL)` / `F_SETFL` with `O_ASYNC | O_NONBLOCK` — enables signal-driven and non-blocking mode on `stdin`.
- `libc::read(STDIN_FILENO, ...)` — used in the drain loop inside the `GOT_SIGIO` check; `O_NONBLOCK` means `read` returns `≤ 0` when no more data is available.
- `nix::sys::signal::sigaction` — installs `sigio_handler` with `SA_RESTART`; same pattern as `self_pipe`.
- `nix::sys::termios::tcgetattr` / `tcsetattr` — saves and restores the terminal state; switches to cbreak-like raw mode (`!ICANON`, `!ECHO`, `!ICRNL`) for immediate per-character delivery.
- `std::sync::atomic::AtomicBool` — written from the async-signal handler (`store(true, Relaxed)`); read and cleared atomically in the main loop (`swap(false, Relaxed)`) to avoid TOCTOU races.

---

## Design notes

### `nix` vs `rustix` split

- `epoll_*` and `select` families live in `nix` because `rustix` does not expose an `Epoll` struct or `FdSet`-based `select`.
- `pipe`, `fcntl_getfl`/`fcntl_setfl`, and raw `read`/`write` use `rustix` because it provides safe, zero-overhead wrappers without requiring `unsafe` at the call site.
- `O_ASYNC`, `F_SETOWN`, and SysV IPC (`msgrcv`) use raw `libc` because neither `rustix` nor `nix` 0.29 wraps them.

### The `Epoll::wait` array vs `Vec` pitfall

`nix::sys::epoll::Epoll::wait(&mut events, timeout)` passes `events.len()` as `maxevents` to the kernel.  A `Vec` created with `Vec::with_capacity(N)` has `len() == 0`, causing the kernel to return `EINVAL`.  Always pass a pre-initialised array:

```rust
// Correct
let mut events = [EpollEvent::empty(); MAX_EVENTS];
let n = ep.wait(&mut events, EpollTimeout::NONE)?;
for ev in &events[..n] { /* ... */ }

// Wrong — len=0 → EINVAL
let mut events = Vec::with_capacity(MAX_EVENTS);
ep.wait(&mut events, EpollTimeout::NONE)?;
```

`multithread_epoll_wait` deliberately uses the wrong form to reproduce the C demo's behaviour; all other binaries use the correct array form.

### Level-triggered vs edge-triggered summary

| Mode | Flag | Wakeup condition | Drain requirement |
|---|---|---|---|
| Level-triggered (LT) | (default) | fd has data available | None; re-fires on next `epoll_wait` |
| Edge-triggered (ET) | `EPOLLET` | fd transitions from empty to non-empty | Must read until `EAGAIN` to avoid missing events |
| Exclusive | `EPOLLEXCLUSIVE` | LT but only one waiter woken | None |
| One-shot | `EPOLLONESHOT` | LT but fires once then disarms | Must `EPOLL_CTL_MOD` to re-arm |
