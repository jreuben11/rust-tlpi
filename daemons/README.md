# daemons — Daemons (TLPI §37)

A Unix daemon is a long-running background process with no controlling terminal, no
parent waiting on it, and no inherited open file descriptors from an interactive session.
The classic creation sequence — double-fork, `setsid(2)`, `chdir("/")`, `umask(0)`,
close-all-fds, reopen stdio to `/dev/null` — is codified in `tlpi_common::daemon::become_daemon`
and exercised by the binaries here.

Key characteristics of a well-written daemon:
- **No controlling terminal**: guaranteed by the double-fork pattern.
- **New session**: `setsid(2)` creates a new session so the daemon is not in the
  calling process's process group or session.
- **Working directory `/`**: prevents the daemon from holding any filesystem mounted.
- **`umask(0)`**: lets the daemon create files with any permissions it chooses.
- **Stdio redirected to `/dev/null`**: ensures accidental `printf`/`eprintln!` calls
  do not fail or produce garbage on a terminal.
- **PID file convention**: daemons write their PID to `/run/<name>.pid` (or `/var/run/`)
  protected by an `F_SETLK` exclusive lock so only one instance runs at a time. This crate
  does not include a `create_pid_file` implementation; see TLPI §55 (file locking) for that
  pattern.
- **`syslog(3)` for logging**: routes messages by facility and priority to `journald`
  (or the legacy `syslogd`) without the daemon managing log files directly.
- **`SIGHUP` for config reload**: because `SIGHUP` has no controlling-terminal meaning
  for daemons, the convention repurposes it as "reload configuration without restarting".

TLPI reference: Chapter 37 (§37).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
TLPI home: <https://man7.org/tlpi/>

---

## Shared Library: `tlpi_common::daemon`

**Source:** `tlpi_common/src/daemon.rs`

This module provides the `become_daemon(flags: u32) -> Result<(), DaemonError>` function
that implements the full double-fork daemonisation sequence described in TLPI §37.2.

### The double-fork pattern

```
original process
    │
    ├─ fork() ── child 1 (not a process-group leader)
    │                │
    │                ├─ setsid()  →  new session, child 1 becomes session leader
    │                │
    │                ├─ fork() ── child 2 (grandchild — NOT session leader)
    │                │                │
    │                │                └─ ... daemon continues here
    │                │
    │                └─ _exit(0)   (child 1 exits)
    │
    └─ _exit(0)      (original process exits)
```

**Why fork twice?** The first fork ensures the child is not a process group leader,
which is the POSIX pre-condition for `setsid(2)`. After `setsid`, child 1 is itself
a session leader. A session leader can acquire a controlling terminal simply by opening
a terminal device (SVR4 behaviour). The second fork produces a grandchild that is in
the new session but is not the session leader — it can never acquire a controlling
terminal automatically.

### Syscall walkthrough

| Step | Crate / function | Why |
|---|---|---|
| First `fork(2)` | `rustix::runtime::kernel_fork` | Safe Rust wrapper around the raw `fork` syscall |
| Parent exits | `libc::_exit(0)` | `_exit` skips Rust drop handlers and stdio flushing — critical after fork to avoid double-flushing buffers |
| `setsid(2)` | `rustix::process::setsid` | Detaches from the parent session and controlling terminal |
| Second `fork(2)` | `rustix::runtime::kernel_fork` | Ensures grandchild cannot become session leader |
| Second parent exits | `libc::_exit(0)` | Same rationale as first parent |
| `umask(2)` | `rustix::process::umask` | Clears file-creation mask so daemon controls permissions fully |
| `chdir(2)` | `rustix::process::chdir` | Changes to `/` to release any mounted filesystem |
| Close all fds | `libc::close` in a loop | `rustix` `debug_assert`s on EBADF; bare `libc::close` silently returns -1, which is the correct behaviour when iterating all fd numbers |
| Open `/dev/null` | `rustix::fs::open` | After closing fd 0, the next `open()` gets fd 0 back (lowest available fd rule) |
| `dup2(0, 1)` / `dup2(0, 2)` | `nix::unistd::dup2` | Redirects stdout and stderr to `/dev/null`; `nix` is used because it provides a typed wrapper that `rustix` does not expose for `dup2` to specific fd numbers |

### Behaviour flags

| Constant | Value | Effect when set |
|---|---|---|
| `BD_NO_CHDIR` | `0x01` | Skip `chdir("/")` |
| `BD_NO_CLOSE_FILES` | `0x02` | Skip closing inherited file descriptors |
| `BD_NO_REOPEN_STD_FDS` | `0x04` | Skip redirecting fd 0/1/2 to `/dev/null` |
| `BD_NO_UMASK0` | `0x08` | Skip clearing the umask |

Pass `0` to apply all steps; OR flags together to suppress specific steps.

### Error type

`DaemonError` (a `thiserror` enum) has one variant per fallible syscall:
`Fork`, `Setsid`, `Chdir`, `OpenDevNull`, `Dup2`.

### Safety contract

`become_daemon` is `unsafe` because `fork(2)` is undefined behaviour in a multi-threaded
process: only the calling thread survives in the child, leaving mutexes, arena allocators,
and background threads in an inconsistent state. Callers must ensure the process is
single-threaded (or call `exec` immediately after `fork`, which this function does not do).

---

## Binaries

### `become_daemon` — [`src/bin/become_daemon.rs`](src/bin/become_daemon.rs)

**TLPI §37.2** | C source: [`become_daemon.c`](https://man7.org/tlpi/code/online/dist/daemons/become_daemon.c.html)

Demonstrates the complete daemonisation sequence by calling `tlpi_common::daemon::become_daemon`
and then writing its new PID to a log file before sleeping indefinitely.

**What it shows:**
- The full double-fork sequence, abstracted through `tlpi_common::daemon`.
- Using `rustix::process::getpid()` after daemonisation to confirm the grandchild PID.
- Writing a PID log file so external processes (test harnesses, supervisors) can locate
  and signal the daemon.
- Why `become_daemon` must be called before any threads are spawned: `fork(2)` only
  duplicates the calling thread; background threads are silently lost in the child.

**Crate usage:**
- `tlpi_common::daemon::become_daemon(0)` — executes the full double-fork + setsid sequence.
- `rustix::process::getpid()` — typed `Pid` return; `.as_raw_nonzero()` avoids a signed/unsigned
  cast.
- `std::fs::OpenOptions` — creates the PID log file; standard library I/O is fine here because
  the daemon has already redirected stdio.

**Usage:** `become_daemon [log-file]`

Default log path: `/tmp/become_daemon.log`.

---

### `test_become_daemon` — [`src/bin/test_become_daemon.rs`](src/bin/test_become_daemon.rs)

**TLPI §37.2** | C source: [`test_become_daemon.c`](https://man7.org/tlpi/code/online/dist/daemons/test_become_daemon.c.html)

Integration test harness that spawns the `become_daemon` binary and verifies the observable
effects of daemonisation: the spawned child exits immediately (double-fork), the grandchild
is reparented to init/systemd, and the PID log is written with a valid PID.

**What it shows:**
- The calling process (this binary) does not need to `wait()` on the daemon: the double-fork
  means the intermediate child exits at once, and the grandchild becomes an orphan adopted
  by PID 1 automatically.
- Using `tempfile::NamedTempFile` to pass a log path to the daemon without hardcoding `/tmp`.
- Why `spawn()` is used instead of `output()` (which would `wait()` and block until the
  daemon terminates — which it never does).
- A 300 ms sleep after spawn is sufficient for two forks, `setsid`, and a log write even
  on a loaded system; the test confirms the PID marker appears in the log.

**Crate usage:**
- `tempfile::NamedTempFile` — provides a unique temp path; the handle keeps the file alive
  until the function returns.
- `std::process::Command::spawn` — non-blocking spawn; `output()` is deliberately avoided.

**Usage:** `test_become_daemon`

---

### `daemon_SIGHUP` — [`src/bin/daemon_SIGHUP.rs`](src/bin/daemon_SIGHUP.rs)

**TLPI §37.3** | C source: [`daemon_SIGHUP.c`](https://man7.org/tlpi/code/online/dist/daemons/daemon_SIGHUP.c.html)

Demonstrates the Unix convention of using `SIGHUP` to trigger a configuration reload in a
daemon. Because daemons have no controlling terminal, `SIGHUP` has no terminal-disconnect
meaning and is repurposed by convention: sending `kill -HUP <pid>` to a daemon asks it to
re-read its configuration file without stopping and restarting.

**What it shows:**
- The async-signal-safe flag pattern: a signal handler does only one thing — atomically sets
  a `static AtomicBool` — and the main event loop checks and clears the flag on each
  iteration before performing the actual (non-async-signal-safe) I/O.
- Why this pattern is safer than calling `writeln!` directly from the signal handler:
  `writeln!` acquires locks (the `BufWriter` internal mutex) and may call heap allocators,
  neither of which is async-signal-safe.
- Using `SaFlags::SA_RESTART` so that system calls interrupted by `SIGHUP` (here,
  `nanosleep` inside `thread::sleep`) restart automatically rather than returning `EINTR`.
- Opening the log file with `O_APPEND` so each `writeln!` call atomically appends to the
  end of the file without seeking — safe for a long-running daemon.

**Signal handler design:**

```rust
static SIGHUP_RECEIVED: AtomicBool = AtomicBool::new(false);

extern "C" fn sighup_handler(_sig: libc::c_int) {
    SIGHUP_RECEIVED.store(true, Ordering::Relaxed);
}
```

`Relaxed` ordering suffices because there is no need to synchronise other memory accesses
between the signal handler and the main loop — only the atomicity of the flag write matters.
`swap(false, Relaxed)` in the main loop atomically reads-and-clears in one operation,
preventing a race where a second `SIGHUP` arrives between a load and a store.

**Crate usage:**

| Call | Crate | Reason |
|---|---|---|
| `sigaction(Signal::SIGHUP, &sa)` | `nix::sys::signal` | Typed `Signal` enum and safe wrapper around `sigaction(2)`; `nix` is preferred over raw `libc::sigaction` |
| `SigAction::new(SigHandler::Handler(...), SaFlags::SA_RESTART, SigSet::empty())` | `nix::sys::signal` | Ergonomic builder for `struct sigaction`; `SA_RESTART` is critical for daemons that use blocking syscalls |
| `rustix::process::getpid()` | `rustix` | Typed PID; `.as_raw_nonzero()` for display |
| `AtomicBool` / `Ordering::Relaxed` | `std::sync::atomic` | Only async-signal-safe operation in the handler |

**Usage:** `daemon_SIGHUP [log-file]`

Default log path: `/tmp/daemon_sighup.log`. Send `kill -HUP <pid>` to trigger a reload
entry in the log. The daemon runs until killed with `SIGTERM` or `SIGKILL`.

---

### `t_syslog` — [`src/bin/t_syslog.rs`](src/bin/t_syslog.rs)

**TLPI §37.5** | C source: [`t_syslog.c`](https://man7.org/tlpi/code/online/dist/daemons/t_syslog.c.html)

Demonstrates the POSIX/BSD syslog API: `openlog(3)`, `syslog(3)`, `closelog(3)`. On
modern Linux, messages are routed to `journald`; on traditional systems they go to
`syslogd` and appear in `/var/log/syslog` or `/var/log/messages`.

**What it shows:**
- `openlog(3)`: establishes a persistent ident string and option flags applied to all
  subsequent `syslog(3)` calls. `LOG_PID` appends `[<pid>]` to every message. `LOG_CONS`
  falls back to the system console if the syslog socket is unavailable (useful during boot).
- `syslog(3)`: routes a message by facility (`LOG_USER` for general user-space programs;
  `LOG_DAEMON` for background services; `LOG_AUTH` for authentication events) and priority
  (`LOG_EMERG`, `LOG_ALERT`, `LOG_CRIT`, `LOG_ERR`, `LOG_WARNING`, `LOG_NOTICE`, `LOG_INFO`,
  `LOG_DEBUG`).
- Using a literal `"%s"` format string rather than the user-supplied message directly:
  `syslog(3)` interprets `%` as a printf directive, creating a format-string injection
  vulnerability if user input is passed as the format argument.
- `closelog(3)`: closes the syslog socket. Optional at process exit but good practice in
  long-running programs to free the file descriptor.

**Why `libc` for syslog:** Neither `rustix` nor `nix` 0.29 provide a wrapper for
`openlog`/`syslog`/`closelog`. This is documented in `CLAUDE.md` under the
"NOT in nix 0.29" section. `libc` is the correct escape hatch here.

**Crate usage:**

| Call | Crate | Reason |
|---|---|---|
| `libc::openlog(ident, LOG_PID \| LOG_CONS, LOG_USER)` | `libc` | No rustix/nix wrapper; libc provides the C-level binding |
| `libc::syslog(LOG_INFO, fmt, msg)` | `libc` | Same; `"%s"` format avoids format-string injection |
| `libc::closelog()` | `libc` | Same |
| `std::ffi::CString` | `std` | Required to pass null-terminated strings to C functions |

**Safety notes:**
- The `ident` `CString` must outlive the `openlog`/`closelog` pair. `openlog(3)` stores
  only a pointer — it does not copy the string. Moving or dropping `ident` before
  `closelog` would leave a dangling pointer in the C library's internal state.
- The `SAFETY:` comment in the source documents this invariant explicitly.

**Usage:** `t_syslog [message]`

Default message: `"hello from t_syslog"`. The message appears in the system journal
(`journalctl -t t_syslog`) or syslog file.

---

## Integration tests (`tests/integration.rs`)

Two integration tests cover the daemonisation machinery end-to-end:

### `test_t_syslog_runs`

Runs `t_syslog "rust-tlpi test message"` as a subprocess and verifies:
- The process exits successfully (`status.success()`).
- stdout contains `"Logged to syslog"`.

This test confirms that the `libc::openlog`/`syslog`/`closelog` sequence compiles,
links, and executes without errors even when no syslog daemon is listening (the kernel
buffers the message or drops it silently).

### `test_become_daemon_writes_pid`

Spawns `become_daemon` with a `NamedTempFile` path, sleeps 500 ms, then reads the
temp file and asserts it contains `"Daemon PID:"`. Verifies the full daemonisation
sequence — double-fork, `setsid`, `chdir`, fd cleanup, `/dev/null` redirect — runs
without error and produces observable output in the grandchild process.

The `#[allow(clippy::zombie_processes)]` annotation is required because `Command::spawn`
intentionally does not call `wait()`: the double-fork means there is no meaningful child
handle to wait on; the grandchild is adopted by PID 1.

---

## Crate dependency summary

| Crate | Role |
|---|---|
| `rustix` | `kernel_fork`, `setsid`, `umask`, `chdir`, `getrlimit`, `getpid`, `fs::open` |
| `nix` | `dup2` (specific fd target), `sigaction`, `SigAction`, `SigHandler`, `SaFlags`, `SigSet`, `Signal` |
| `libc` | `_exit` (post-fork exit without flushing Rust buffers), `close` (EBADF-tolerant fd loop), `openlog`/`syslog`/`closelog` (no rustix/nix wrapper) |
| `anyhow` | Top-level error propagation in `main()` for all binaries |
| `thiserror` | Typed `DaemonError` in `tlpi_common::daemon` |
| `tempfile` | `NamedTempFile` in tests and `test_become_daemon` binary |
| `tlpi_common` | `daemon::become_daemon`, `daemon::BD_*` flag constants |
