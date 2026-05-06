# tlpi_common — Shared Library (workspace utility crate)

`tlpi_common` provides shared utilities used across all workspace members — error-printing
helpers (equivalents of TLPI's `error_functions.c`), the daemon helper (double-fork
daemonisation), errno symbolic name lookup, CLI numeric argument parsing, a current-time
formatter, and an `Itimerspec` string parser.

No TLPI chapter mapping — this is project infrastructure.  
C source reference: https://man7.org/tlpi/code/online/all_files_by_chapter.html  
(`tlpi_hdr.h`, `error_functions.c`, `get_num.c`, `curr_time.c`, `ename.c.inc`)

---

## Modules

### `error` — [`src/error.rs`](src/error.rs)

Equivalents of TLPI's `usageErr()`, `cmdLineErr()`, and `fatal()` from `error_functions.c`.

All three functions flush stdout before writing to stderr to prevent interleaved output
when both streams are redirected to the same file.  They are marked `#[cold]` to hint to
LLVM that error paths are not the hot path.

| Function | Prints | Exits |
|---|---|---|
| `usage_err(msg)` | `"Usage: {msg}"` | status 1 |
| `cmd_line_err(msg)` | `"Command-line usage error: {msg}"` | status 1 |
| `fatal(msg)` | `"ERROR: {msg}"` | status 1 |

All accept `impl fmt::Display`, so they work with `&str`, `String`, `anyhow::Error`, and
any type that implements `Display`.  They return `!` (diverge), so the compiler knows they
never return.

---

### `daemon` — [`src/daemon.rs`](src/daemon.rs)

Implements `become_daemon(flags: u32) -> Result<(), DaemonError>`, the classic double-fork
daemonisation sequence from TLPI §37.2.

**Double-fork sequence:**

1. First `fork()` — parent calls `libc::_exit(0)`.  Child is not a process group leader,
   which is required before `setsid(2)` can succeed.
2. `setsid(2)` — creates a new session; child becomes session leader.  Detaches from any
   controlling terminal inherited from the parent.
3. Second `fork()` — parent calls `libc::_exit(0)`.  Grandchild is not the session leader
   and therefore cannot accidentally acquire a controlling terminal (SVR4 behaviour).
4. `umask(0)` — clears the process umask so the daemon can create files with any permission.
5. `chdir("/")` — prevents the daemon from holding a filesystem mounted.
6. Close all inherited fds — iterates from 0 to `RLIMIT_NOFILE` (fallback: 8192).
   Uses `libc::close` directly because `rustix` debug-asserts on `EBADF` for fds that were
   never open.
7. Reopen fd 0/1/2 to `/dev/null` (RDWR) — opens `/dev/null` which gets fd 0 back as the
   lowest available, then `dup2(0, 1)` and `dup2(0, 2)` redirect stdout/stderr to the same
   null sink.  `std::mem::forget` is called on the `OwnedFd` returned by `open` to prevent
   it closing fd 0 on drop.

`libc::_exit` is used (not `std::process::exit`) so that Rust drop handlers and stdio
buffers from the parent process are never flushed in the child.

**Behaviour flags** (bitfield, combinable with `|`):

| Constant | Value | Effect when set |
|---|---|---|
| `BD_NO_CHDIR` | `0x01` | Skip step 5 — do not `chdir("/")` |
| `BD_NO_CLOSE_FILES` | `0x02` | Skip step 6 — do not close inherited fds |
| `BD_NO_REOPEN_STD_FDS` | `0x04` | Skip step 7 — do not reopen fd 0/1/2 |
| `BD_NO_UMASK0` | `0x08` | Skip step 4 — do not clear umask |

**Error type:**

```rust
pub enum DaemonError {
    Fork,           // fork() returned an error
    Setsid,         // setsid() failed
    Chdir,          // chdir("/") failed
    OpenDevNull,    // open("/dev/null") failed or returned fd != 0
    Dup2,           // dup2() to fd 1 or 2 failed
}
```

**Safety contract:** `become_daemon` is `unsafe fn`.  It must be called from a
single-threaded context.  Calling after spawning threads is undefined behaviour per POSIX
because only async-signal-safe functions may be used between `fork()` and `exec()`.

**Crates used:** `rustix` (`kernel_fork`, `setsid`, `chdir`, `umask`, `getrlimit`, `open`),
`nix` (`dup2`), `libc` (`_exit`, `close`).

---

### `ename` — [`src/ename.rs`](src/ename.rs)

Mirrors TLPI's `ename.c` errno-to-name table (Appendix C).

**`errno_name(code: i32) -> String`**

Returns the symbolic name for a Linux errno value, e.g. `errno_name(22)` → `"EINVAL"`.
Returns `"UnknownErrno"` for codes not recognised by the OS (including 0).

Delegates to `nix::errno::Errno::from_raw(code)` and its `Debug` implementation, which
covers all Linux errno values.  This avoids maintaining a manual lookup table like the C
version does.

---

### `parse` — [`src/parse.rs`](src/parse.rs)

Mirrors `getLong` / `getInt` from TLPI's `lib/get_num.c`.

Many TLPI binaries accept numeric CLI arguments with optional constraints.  Rather than
duplicating the parsing logic in every binary, it lives here.

**Flags** (bitfield, combinable with `|`):

| Constant | Value | Meaning |
|---|---|---|
| `GN_NONNEG` | `0x01` | Value must be ≥ 0 |
| `GN_GT_0` | `0x02` | Value must be > 0 |
| `GN_ANY_BASE` | `0x04` | Auto-detect base: `0x`→hex, `0`→octal, else decimal |
| `GN_BASE_8` | `0x08` | Always interpret as octal |
| `GN_BASE_16` | `0x10` | Always interpret as hexadecimal (`0x` prefix optional) |

**Functions:**

- `get_long(arg: &str, flags: u32) -> Result<i64, ParseNumError>` — mirrors `getLong(3)`.
- `get_int(arg: &str, flags: u32) -> Result<i32, ParseNumError>` — mirrors `getInt(3)`;
  returns `OutOfRange` if the parsed `i64` does not fit in `i32`.

**Error type:**

```rust
pub enum ParseNumError {
    Empty,                   // empty string input
    NonNumeric(String),      // non-numeric characters present
    OutOfRange(String),      // integer overflow or i32 truncation
    Negative,                // GN_NONNEG violated
    NotPositive,             // GN_GT_0 violated
}
```

---

### `time` — [`src/time.rs`](src/time.rs)

Mirrors `curr_time()` from TLPI's `lib/curr_time.c`.

**`curr_time() -> Option<String>`**

Returns the current local time as `"HH:MM:SS"`.  Used in TLPI examples that prefix log
messages with a timestamp for correlation across concurrent processes.

Uses `rustix::time::clock_gettime(ClockId::Realtime)` for the high-resolution clock read,
then `libc::localtime_r(3)` for timezone-aware broken-down time conversion.  There is no
pure-Rust equivalent in `std`, `rustix`, or `nix` for timezone-local formatting without an
external crate, making the `libc` bridge necessary here.

Returns `None` only if `localtime_r` returns a null pointer (not expected in practice).

---

### `itimerspec` — [`src/itimerspec.rs`](src/itimerspec.rs)

Mirrors `itimerspecFromStr` from TLPI's timer utilities.

**`itimerspec_from_str(s: &str) -> Result<Itimerspec, ItimerspecError>`**

Parses the compact textual format used in TLPI CLI programs for POSIX interval timers
(`timer_settime(2)`, `timerfd_settime(2)`):

```
value_sec[/value_nsec][:interval_sec[/interval_nsec]]
```

- `it_value` is the time until first expiry (`0` = disarmed).
- `it_interval` is the repeat interval after first expiry (`0` = one-shot).
- Omitted components default to zero.

Examples:

| Input | `it_value` | `it_interval` |
|---|---|---|
| `"5"` | 5s 0ns | 0 (one-shot) |
| `"2/500000000"` | 2s 500ms | 0 (one-shot) |
| `"5:1"` | 5s | 1s repeat |
| `"2/100000000:1/200000000"` | 2.1s | 1.2s repeat |

**Error type:**

```rust
pub enum ItimerspecError {
    InvalidNumber(String),  // a numeric component could not be parsed as i64
}
```

Returns `rustix::time::Itimerspec` / `rustix::time::Timespec` directly, so callers can
pass the result straight to `rustix` timer syscalls.

---

## Crate usage

| Crate | Used in | Purpose |
|---|---|---|
| `rustix` | `daemon`, `time`, `itimerspec` | `kernel_fork`, `setsid`, `chdir`, `umask`, `getrlimit`, `open`, `clock_gettime` |
| `nix` | `daemon`, `ename` | `dup2`, `Errno::from_raw` for symbolic name lookup |
| `libc` | `daemon`, `time` | `_exit`, `close`, `localtime_r` (no rustix/nix equivalent) |
| `thiserror` | `daemon`, `parse`, `itimerspec` | `#[derive(Error)]` typed error enums for library crates |

`anyhow` is intentionally absent — it is for binary crates only; library error types use
`thiserror` typed enums so callers can match on individual variants.
