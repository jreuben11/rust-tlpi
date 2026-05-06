# pmsg — POSIX Message Queues (TLPI §52)

POSIX message queues (`mq_open(3)`, `mq_send(3)`, `mq_receive(3)`, `mq_close(3)`,
`mq_unlink(3)`, `mq_notify(3)`) provide named, priority-ordered IPC channels.  Each
queue is identified by a slash-prefixed name (e.g. `/myqueue`) and is backed by a kernel
object with a corresponding entry in the `/dev/mqueue` virtual filesystem.  Messages carry
an integer priority; `mq_receive` always returns the highest-priority message first, with
equal-priority messages in FIFO order.  Queue capacity and maximum message size are fixed
at creation time via `mq_attr`.

TLPI reference: Chapter 52 (§52).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI home: https://man7.org/tlpi/

---

## Binaries

### `pmsg_create` — [`src/bin/pmsg_create.rs`](src/bin/pmsg_create.rs)

**TLPI §52.4** | C source: [`pmsg_create.c`](https://man7.org/tlpi/code/online/dist/pmsg/pmsg_create.c.html)

Creates or opens a POSIX message queue.  Demonstrates `mq_open(3)` with creation flags
and `mq_attr` to set queue capacity and message-size limits.

**Usage:**
```
pmsg_create [-cx] [-m maxmsg] [-s msgsize] /mq-name
  -c  O_CREAT — create if absent
  -x  O_EXCL  — fail if already present
  -m  maximum number of queued messages (default 10)
  -s  maximum message size in bytes (default 2048)
```

**Crate usage:**
- `nix::mqueue::mq_open(name, flags, mode, Some(&attr))` — wraps `mq_open(3)`.  The
  returned `OwnedFd`-backed descriptor closes automatically on drop, so no explicit
  `mq_close` call is needed.  The kernel allocates the queue object with the given
  `mq_attr` limits; these are immutable after creation (only `O_NONBLOCK` can be toggled
  with `mq_setattr`).
- `nix::mqueue::MqAttr::new(0, maxmsg, msgsize, 0)` — constructs the `mq_attr` struct
  passed to `mq_open`.  The first field (`mq_flags`) is ignored on creation; the kernel
  uses the open flags instead.
- `nix::mqueue::MQ_OFlag` — bitflag type wrapping `O_RDONLY/O_RDWR/O_WRONLY/O_CREAT/O_EXCL`.
- `nix::mqueue::mq_attr_member_t` — the platform-specific integer type (`i64` on Linux
  x86_64) used for `mq_attr` fields.
- `nix::sys::stat::Mode::from_bits_truncate(0o666)` — permission bits applied when
  creating a new queue (subject to `umask`).

**Key kernel behaviour:** The queue persists in `/dev/mqueue/` until `mq_unlink` removes
the name; all processes that still hold open descriptors continue to use it.  `cat
/dev/mqueue/<name>` shows `QSIZE:0 NOTIFY:0 SIGNO:0 NOTIFY_PID:0` reflecting the live
state.

---

### `pmsg_send` — [`src/bin/pmsg_send.rs`](src/bin/pmsg_send.rs)

**TLPI §52.5** | C source: [`pmsg_send.c`](https://man7.org/tlpi/code/online/dist/pmsg/pmsg_send.c.html)

Sends a single message to an existing queue.

**Usage:**
```
pmsg_send [-n] /mq-name msg [priority]
  -n  O_NONBLOCK — return EAGAIN immediately if queue is full
```

**Crate usage:**
- `nix::mqueue::mq_open(name, O_WRONLY [| O_NONBLOCK], ...)` — opens an existing queue
  write-only.  Write-only access prevents receiving, which is enforced by the kernel.
- `nix::mqueue::mq_send(&mqd, msg_bytes, priority)` — wraps `mq_send(3)`.  The kernel
  inserts the message at the position determined by `priority`; higher values sort
  earlier.  If the queue is full and `O_NONBLOCK` is clear the call blocks; with
  `O_NONBLOCK` it returns `EAGAIN`.
- Priority range on Linux is 0–32767 (`MQ_PRIO_MAX - 1`); 0 is the lowest priority.

**Key kernel behaviour:** Messages with the same priority are returned FIFO.  A message
larger than `mq_msgsize` results in `EMSGSIZE`.

---

### `pmsg_receive` — [`src/bin/pmsg_receive.rs`](src/bin/pmsg_receive.rs)

**TLPI §52.5** | C source: [`pmsg_receive.c`](https://man7.org/tlpi/code/online/dist/pmsg/pmsg_receive.c.html)

Removes and prints the highest-priority message from a queue.

**Usage:**
```
pmsg_receive [-n] /mq-name
  -n  O_NONBLOCK — return EAGAIN immediately if queue is empty
```

**Crate usage:**
- `nix::mqueue::mq_getattr(&mqd)` — fetches `mq_attr` before the receive to determine
  `mq_msgsize`.  The receive buffer must be at least `mq_msgsize` bytes; passing a
  shorter buffer causes `EMSGSIZE`.
- `nix::mqueue::mq_receive(&mqd, &mut buf, &mut prio)` — wraps `mq_receive(3)`.
  Returns the number of bytes in the message and writes the message priority into `prio`.
  Blocks if the queue is empty (unless `O_NONBLOCK`).
- The implementation uses `attr.msgsize()` to allocate the buffer dynamically via
  `vec![0u8; msgsize]`, then truncates to the actual received length.

**Key kernel behaviour:** `mq_receive` removes the message from the queue atomically.
With `O_NONBLOCK` on an empty queue the kernel returns `EAGAIN`.

---

### `pmsg_getattr` — [`src/bin/pmsg_getattr.rs`](src/bin/pmsg_getattr.rs)

**TLPI §52.4** | C source: [`pmsg_getattr.c`](https://man7.org/tlpi/code/online/dist/pmsg/pmsg_getattr.c.html)

Displays the attributes of an existing queue.

**Usage:**
```
pmsg_getattr /mq-name
```

**Crate usage:**
- `nix::mqueue::mq_getattr(&mqd)` — wraps `mq_getattr(3)`.  Returns an `MqAttr` value
  exposing four fields via accessor methods:
  - `maxmsg()` — maximum number of messages the queue can hold (set at creation, immutable)
  - `msgsize()` — maximum size in bytes of any one message (set at creation, immutable)
  - `curmsgs()` — current number of messages in the queue (live, changes with every
    send/receive)
  - `flags()` — `O_NONBLOCK` bit; can be changed with `mq_setattr`
- Opening with `O_RDONLY` is sufficient; read access is all `mq_getattr` needs.

**Key kernel behaviour:** `maxmsg` and `msgsize` are kernel-enforced immutable properties.
Unprivileged processes are limited to `maxmsg ≤ /proc/sys/fs/mqueue/msg_max` and
`msgsize ≤ /proc/sys/fs/mqueue/msgsize_max`.

---

### `pmsg_unlink` — [`src/bin/pmsg_unlink.rs`](src/bin/pmsg_unlink.rs)

**TLPI §52.4** | C source: [`pmsg_unlink.c`](https://man7.org/tlpi/code/online/dist/pmsg/pmsg_unlink.c.html)

Removes a queue name from `/dev/mqueue/`.

**Usage:**
```
pmsg_unlink /mq-name
```

**Crate usage:**
- `nix::mqueue::mq_unlink(name)` — wraps `mq_unlink(3)`.  Removes the name entry from
  the mqueue filesystem.  If processes still hold open descriptors, the underlying queue
  object persists until the last descriptor is closed; it is simply unreachable by name.
  Opening the same name after `mq_unlink` creates a brand-new queue.

**Key kernel behaviour:** Analogous to `unlink(2)` on regular files — name removal is
decoupled from the lifetime of the kernel object.

---

### `mq_notify_sig` — [`src/bin/mq_notify_sig.rs`](src/bin/mq_notify_sig.rs)

**TLPI §52.6** | C source: [`mq_notify_sig.c`](https://man7.org/tlpi/code/online/dist/pmsg/mq_notify_sig.c.html)

Demonstrates `mq_notify(3)` with `SIGEV_SIGNAL`: the process receives `SIGUSR1` when a
message arrives on a previously empty queue.

**Usage:**
```
mq_notify_sig /mq-name
```

**Crate usage and libc rationale:**
- `libc::mq_notify(mqd_raw, &sev)` — `mq_notify` is **absent from nix 0.29**; the raw
  libc call is required.  The function registers a one-shot `sigevent` notification:
  once a message arrives the registration is automatically cancelled and must be
  re-installed.
- `libc::sigevent` constructed with `std::mem::zeroed()` and then:
  - `sigev_notify = SIGEV_SIGNAL` — deliver a real-time signal
  - `sigev_signo = SIGUSR1` — the signal to send
- `libc::pause()` — suspends the main thread until any signal arrives; nix does not wrap
  `pause(2)` in a form useful here (`nix::unistd::pause()` is available but returns
  `Infallible`, so plain `libc::pause()` is used for clarity in the event loop).
- `nix::sys::signal::sigaction` — installs the `SIGUSR1` handler with `SA_RESTART`.
- `static AtomicI32 GOT_NOTIFY` — signal-handler-safe communication between the `extern
  "C" fn handler` and the main loop; `Ordering::Release`/`AcqRel` ensures visibility
  across the async delivery boundary.
- `static AtomicI32 MQD_RAW` — stores the raw `mqd_t` (`i32` on Linux) so the handler
  can re-register without a closure (closures are not `extern "C"`).

**Key kernel behaviour:** `mq_notify` is one-shot: the registration is removed when the
notification fires.  The main loop re-registers with `register_notify(raw)?` after
draining the queue.  Only one process may be registered at a time; a second `mq_notify`
on the same queue returns `EBUSY`.

---

### `mq_notify_siginfo` — [`src/bin/mq_notify_siginfo.rs`](src/bin/mq_notify_siginfo.rs)

**TLPI §52.6** | C source: [`mq_notify_siginfo.c`](https://man7.org/tlpi/code/online/dist/pmsg/mq_notify_siginfo.c.html)

Extends `mq_notify_sig` by embedding the queue descriptor in `sigevent.sigev_value`
so the three-argument `SA_SIGINFO` handler can identify the queue without a global
variable.

**Usage:**
```
mq_notify_siginfo /mq-name
```

**Crate usage and libc rationale:**
- `libc::mq_notify(mqd_raw, &sev)` — same absence rationale as `mq_notify_sig`.
- `libc::sigval { sival_ptr: mqd_raw as usize as *mut libc::c_void }` — on Linux/glibc
  `sigval` is a struct containing only `sival_ptr: *mut c_void` (not a union with
  `sival_int`).  To store an `i32` queue descriptor, it is widened to `usize` and stored
  in `sival_ptr`; the handler reads it back with `sival_ptr as libc::c_int`.
- `SigHandler::SigAction(handler_siginfo)` with `SaFlags::SA_SIGINFO` — installs the
  three-argument form `extern "C" fn(_sig, *mut siginfo_t, *mut c_void)`.  The handler
  reads `(*si).si_value().sival_ptr` to recover the queue descriptor.
- `unsafe { (*si).si_value().sival_ptr as libc::c_int }` — the `.si_value()` accessor
  is provided by the libc crate for `siginfo_t`; the cast reverses the usize encoding
  above.
- `static AtomicI32 NOTIFIED_MQD` — stores the decoded descriptor for the main loop to
  check after `pause()` returns.

**Key kernel behaviour:** `SA_SIGINFO` tells the kernel to fill the full `siginfo_t`,
including `si_value`.  The value is whatever was placed in `sigevent.sigev_value` at
registration time.  This avoids the need for a separate global to track which queue fired.

---

### `mq_notify_sigwaitinfo` — [`src/bin/mq_notify_sigwaitinfo.rs`](src/bin/mq_notify_sigwaitinfo.rs)

**TLPI §52.6** | C source: [`mq_notify_sigwaitinfo.c`](https://man7.org/tlpi/code/online/dist/pmsg/mq_notify_sigwaitinfo.c.html)

Uses `sigwaitinfo(2)` to synchronously consume the `SIGUSR1` notification instead of
installing a signal handler, eliminating the async-signal-safety constraint entirely.

**Usage:**
```
mq_notify_sigwaitinfo /mq-name
```

**Crate usage and libc rationale:**
- `nix::sys::signal::sigprocmask(SIG_BLOCK, Some(&mask), None)` — blocks `SIGUSR1` so it
  stays pending until `sigwaitinfo` consumes it.  Blocking must happen before calling
  `mq_notify` to eliminate the race where a notification arrives after registration but
  before the mask is applied.
- `libc::sigwaitinfo(mask.as_ref(), &mut si)` — **absent from nix 0.29**; the libc call
  is required.  Atomically removes the pending signal from the process's pending-signal
  set and fills `si` with `siginfo_t`.  Returns the signal number or -1/`EINTR`.
- `libc::mq_notify(mqd_raw, &sev)` — same absence rationale; `sev` embeds the queue
  descriptor in `sival_ptr` (see `mq_notify_siginfo` for the `sigval` encoding note).
- `libc::sigevent` — constructed with `std::mem::zeroed()`, then `sigev_notify =
  SIGEV_SIGNAL`, `sigev_signo = SIGUSR1`.

**Key kernel behaviour:** `sigwaitinfo` is the synchronous counterpart to a signal
handler.  Because the signal is blocked, the kernel never invokes a handler; instead the
thread blocks inside `sigwaitinfo` until the signal is pending.  `EINTR` can occur if a
different signal arrives; the loop re-calls `sigwaitinfo` in that case.  After each
notification the program re-registers and loops.

---

### `mq_notify_thread` — [`src/bin/mq_notify_thread.rs`](src/bin/mq_notify_thread.rs)

**TLPI §52.6** | C source: [`mq_notify_thread.c`](https://man7.org/tlpi/code/online/dist/pmsg/mq_notify_thread.c.html)

Demonstrates `mq_notify` with `SIGEV_THREAD`: the kernel spawns a new POSIX thread and
calls a callback function when a message arrives.

**Usage:**
```
mq_notify_thread /mq-name
```

**Crate usage and libc rationale:**
- `libc::mq_notify(mqd_raw, ptr)` — `mq_notify` absent from nix 0.29.
- `#[repr(C)] struct SigeventThread` — the standard libc `sigevent` type exposes only
  `sigev_notify_thread_id` in the union's first slot.  For `SIGEV_THREAD`, the kernel
  requires `sigev_notify_function` (a function pointer) and `sigev_notify_attributes`
  (a `*mut pthread_attr_t`) at specific offsets.  A hand-crafted `repr(C)` struct
  matching the glibc/kernel x86_64 ABI layout is used:
  ```
  sigev_value              (sigval, 8 bytes)
  sigev_signo              (i32,    4 bytes)
  sigev_notify             (i32,    4 bytes)
  sigev_notify_function    (*fn,    8 bytes)
  sigev_notify_attributes  (*mut,   8 bytes)
  _pad                     ([u32;8], 32 bytes)
  ```
  This is cast to `*const libc::sigevent` for the `mq_notify` call.
- `libc::mq_getattr` / `libc::mq_receive` — used inside `thread_callback` because the
  callback runs in a thread spawned by the kernel and must not hold Rust-managed types.
- `static AtomicI32 MQD_RAW` — the callback is an `extern "C"` function and cannot
  capture a Rust closure; the queue descriptor is communicated via an atomic global.
- Re-registration inside `thread_callback` before returning keeps notifications
  continuous.  If re-registration happened after draining, a message arriving in the gap
  would be silently lost.
- `unsafe impl Send + Sync for SigeventThread` — the struct contains a raw pointer
  (`sigev_notify_attributes`), which is always `null_mut()` here; the impls are sound
  because the struct is used as a const value passed to `mq_notify` and never aliased.

**Key kernel behaviour:** `SIGEV_THREAD` uses the POSIX timer / AIO thread pool inside
the kernel (`SIGEV_THREAD_ID` is the internal mechanism).  Each notification spawns one
thread from glibc's internal pool; the callback runs asynchronously relative to the main
thread.  `pthread_attr_t* = null` means default thread attributes (joinable, default
stack size).

---

### `mq_notify_via_signal` — [`src/bin/mq_notify_via_signal.rs`](src/bin/mq_notify_via_signal.rs)

**TLPI §52.6** | C source: [`mq_notify_via_signal.c`](https://man7.org/tlpi/code/online/dist/pmsg/mq_notify_via_signal.c.html)

Shows the canonical persistent-notification pattern: re-register *inside* the signal
handler, before draining, to close the race window where a new message could arrive
after the drain but before re-registration.

**Usage:**
```
mq_notify_via_signal /mq-name
```

**Crate usage and libc rationale:**
- `libc::mq_notify` / `libc::mq_receive` / `libc::mq_getattr` — all used inside the
  `extern "C" fn handler` because the handler is async, and only async-signal-safe
  functions may be called within it.  `nix` wrappers are not safe to call from signal
  handlers (they may allocate or use thread-local storage).
- `libc::write(STDOUT_FILENO, ...)` — used instead of `println!` inside the handler.
  `println!` acquires a mutex internally (not async-signal-safe); raw `write(2)` is on
  POSIX's list of safe functions.
- `nix::sys::signal::SigSet::suspend()` — wraps `sigsuspend(2)`.  The main loop blocks
  `SIGUSR1` via `sigprocmask`, then calls `sigsuspend` with an empty mask, atomically
  unblocking `SIGUSR1` and suspending.  This removes the race between unblocking and
  sleeping that would exist with separate `sigprocmask` + `pause` calls.
- `static AtomicI32 MQD_RAW` / `static AtomicI32 MSGSIZE` — carry queue state into the
  handler without global `unsafe` statics.
- `libc::sigevent` + `sival_ptr` encoding — same pattern as other notify binaries; see
  `mq_notify_siginfo` for the `sigval` struct note.

**Key kernel behaviour:** Re-registering before draining in the handler is critical.  If
a second message arrives after the drain and before `mq_notify` is called again, the
notification fires immediately upon re-registration (since the queue is non-empty).  This
guarantees no messages are silently dropped.

---

### `mq_notify_via_thread` — [`src/bin/mq_notify_via_thread.rs`](src/bin/mq_notify_via_thread.rs)

**TLPI §52.6** | C source: [`mq_notify_via_thread.c`](https://man7.org/tlpi/code/online/dist/pmsg/mq_notify_via_thread.c.html)

The thread variant of the persistent-notification pattern: the `SIGEV_THREAD` callback
re-registers before draining, then processes all queued messages.

**Usage:**
```
mq_notify_via_thread /mq-name
```

**Crate usage and libc rationale:**
- `#[repr(C)] struct SigeventThread` — identical layout to `mq_notify_thread`; see that
  entry for the full ABI rationale.
- `libc::mq_notify` / `libc::mq_getattr` / `libc::mq_receive` — called from the `extern
  "C" fn thread_fn` callback.  The callback runs in a thread created by glibc's timer
  thread pool; it is ordinary code (not a signal handler), so `println!` is safe here.
- `do_register(mqd_raw)` called at the top of `thread_fn` before draining — same
  race-avoidance rationale as `mq_notify_via_signal`: if a message arrives after the
  drain but before re-registration, no notification would fire.  By registering first,
  the pending message triggers an immediate re-notification.
- `static AtomicI32 MQD_RAW` — descriptor shared between the main thread and all
  callback invocations.
- `std::mem::MaybeUninit::<libc::mq_attr>::uninit()` + `assume_init()` — avoids zero-
  initialising the struct, matching the C idiom.  Safe because `mq_getattr` fully
  initialises the struct before `assume_init` is called.
- Main thread loops on `std::thread::sleep` rather than `pause`, because there is nothing
  for the main thread to do — all work is handled in callback threads.

**Key kernel behaviour:** Unlike `SIGEV_SIGNAL`, `SIGEV_THREAD` does not require
blocking or signal masks.  The kernel delivers the notification via an internal POSIX
timer thread, completely decoupled from the process's signal state.  Multiple messages
can accumulate between notifications; the callback must drain the queue in a loop.

---

## Notification mechanism comparison

| Binary | Mechanism | nix | libc | Key pattern |
|---|---|---|---|---|
| `mq_notify_sig` | `SIGEV_SIGNAL` + handler | `sigaction`, `mq_open`, `mq_receive` | `mq_notify`, `pause` | atomic flag, main-loop drain |
| `mq_notify_siginfo` | `SIGEV_SIGNAL` + `SA_SIGINFO` handler | `sigaction`, `mq_open`, `mq_receive` | `mq_notify`, `pause` | mqd in `si_value` |
| `mq_notify_sigwaitinfo` | `SIGEV_SIGNAL` + `sigwaitinfo` | `sigprocmask`, `mq_open`, `mq_receive` | `mq_notify`, `sigwaitinfo` | synchronous, no handler |
| `mq_notify_thread` | `SIGEV_THREAD` callback | `mq_open` | `mq_notify`, `mq_receive`, `mq_getattr` | custom `SigeventThread` ABI struct |
| `mq_notify_via_signal` | `SIGEV_SIGNAL` + persistent re-reg | `sigaction`, `sigprocmask`, `mq_open` | `mq_notify`, `mq_receive`, `write` | re-reg before drain |
| `mq_notify_via_thread` | `SIGEV_THREAD` + persistent re-reg | `mq_open` | `mq_notify`, `mq_receive`, `mq_getattr` | re-reg before drain in thread_fn |

---

## nix vs libc split

**Wrapped by nix 0.29 (`nix::mqueue`):**
- `mq_open` — `nix::mqueue::mq_open`
- `mq_send` — `nix::mqueue::mq_send`
- `mq_receive` — `nix::mqueue::mq_receive`
- `mq_getattr` — `nix::mqueue::mq_getattr`
- `mq_unlink` — `nix::mqueue::mq_unlink`
- `MqAttr`, `MQ_OFlag`, `mq_attr_member_t` — type aliases and builders

**NOT wrapped by nix 0.29 — use `libc` directly:**
- `mq_notify(3)` — entirely absent; all notify binaries use `libc::mq_notify`
- `sigevent` / `SIGEV_SIGNAL` / `SIGEV_THREAD` — libc types; the `SIGEV_THREAD` variant
  additionally requires a hand-rolled `#[repr(C)]` struct because libc's `sigevent` does
  not expose `sigev_notify_function`
- `sigwaitinfo(2)` — absent from nix 0.29; used directly via `libc::sigwaitinfo`
- `pause(2)` — `libc::pause()` used in event loops; `nix::unistd::pause()` is available
  but returns `Infallible` making the loop syntax awkward

---

## `/dev/mqueue` filesystem

Every POSIX message queue appears as a file under `/dev/mqueue/` (mount type `mqueue`).
The file is created by `mq_open` with `O_CREAT` and deleted by `mq_unlink`.  Reading
the file shows live queue state:

```
$ cat /dev/mqueue/myqueue
QSIZE:32         NOTIFY:1   SIGNO:10   NOTIFY_PID:1234
```

- `QSIZE` — total bytes of data currently stored in the queue
- `NOTIFY` — 1 if a process is registered for notification
- `SIGNO` — signal number to deliver (for `SIGEV_SIGNAL` registrations)
- `NOTIFY_PID` — PID of the registered process

The per-process limits and system-wide defaults are in `/proc/sys/fs/mqueue/`.
