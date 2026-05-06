# loginacct — Login Accounting (TLPI §40)

The Linux kernel does not record login/logout events itself; instead, the C library and
login programs cooperate to maintain three accounting files.  `utmp` (typically
`/var/run/utmp`) holds the set of *currently active* sessions.  `wtmp`
(`/var/log/wtmp`) is the append-only historical log of every login and logout event.
`lastlog` (`/var/log/lastlog`) is a sparse, UID-indexed flat file whose record at
offset `uid * sizeof(struct lastlog)` stores the most recent login for that user.

The POSIX/XSI utmpx API (`getutxent(3)` / `pututxline(3)` / `updwtmpx(3)`) is the
standard interface for reading and writing these files.  Each record is a `struct utmpx`
containing a type tag, a PID, the terminal line name, a short ID, username, hostname,
exit-status info, session number, IPv4 address, and a microsecond-precision timestamp.

Record type constants:
- `EMPTY` — unused/invalid record slot
- `RUN_LVL` — system run-level change
- `BOOT_TIME` — system boot timestamp
- `OLD_TIME` / `NEW_TIME` — clock-change bracket records
- `INIT_PROCESS` — process spawned by init
- `LOGIN_PROCESS` — getty or similar waiting for login
- `USER_PROCESS` — active user session (login writes this)
- `DEAD_PROCESS` — session has ended (logout writes this)

Neither `rustix` nor `nix` 0.29 wraps the utmpx API or the lastlog file layout, so
all three binaries in this crate use `libc` exclusively for login-accounting calls.

TLPI reference: Chapter 40 (§40).  
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>  
TLPI book page: <https://man7.org/tlpi/>

---

## Binaries

### `dump_utmpx` — [`src/bin/dump_utmpx.rs`](src/bin/dump_utmpx.rs)

**TLPI §40.2** | C source: [`dump_utmpx.c`](https://man7.org/tlpi/code/online/dist/loginacct/dump_utmpx.c.html)

Iterates over all records in a utmpx-format file (default: `/var/run/utmp`; any path
may be supplied as an argument) and prints a formatted table showing every field.  The
output mirrors what tools such as `who(1)` and `last(1)` compute from the same raw data.

**Crate usage:**

- `libc::utmpxname(path)` — redirects subsequent `getutxent` calls to a caller-supplied
  path.  The function must be called before `setutxent`.  Returns `−1` on error (the
  only errno-signalling call in the utmpx sequence).  Used here so that `dump_utmpx
  /var/log/wtmp` reads the history file rather than the live utmp file.

- `libc::setutxent()` — rewinds the utmpx stream to the first record (equivalent to
  `rewind(3)` on the underlying file).  Always called before a traversal to ensure
  deterministic ordering.

- `libc::getutxent()` — returns a pointer to a *static internal buffer* holding the
  next `utmpx` record; returns `NULL` at EOF.  Because the buffer is reused on each
  call, the pointer must be dereferenced immediately and all fields copied out before
  the next call.

- `libc::endutxent()` — closes the underlying file descriptor opened by `setutxent`.
  Called unconditionally at the end to avoid fd leaks.

- `libc::ctime_r(tv_sec, buf)` — formats the Unix timestamp stored in `ut_tv.tv_sec`
  as a human-readable string into a caller-supplied 26-byte buffer.  The `_r` variant
  is used (rather than `ctime`) because it is thread-safe and avoids a global static
  buffer.

**`struct utmpx` fields used:**

| Field | Type | Meaning |
|---|---|---|
| `ut_type` | `c_short` | Record type constant (see list above) |
| `ut_pid` | `pid_t` | PID of the login process |
| `ut_line` | `[c_char; 32]` | Terminal device name (without `/dev/`) |
| `ut_id` | `[c_char; 4]` | Short terminal identifier (last chars of line) |
| `ut_user` | `[c_char; 32]` | Username |
| `ut_host` | `[c_char; 256]` | Hostname for remote logins |
| `ut_exit` | `exit_status` | Exit status for `DEAD_PROCESS` records (`e_termination`, `e_exit`) |
| `ut_session` | `c_long` | Session ID |
| `ut_addr_v6` | `[i32; 4]` | IPv4 address in `ut_addr_v6[0]` (network byte order) |
| `ut_tv` | `timeval` | Timestamp of the event |

**IPv4 address decoding:** `ut_addr_v6[0]` stores a 32-bit IPv4 address in network
byte order.  The code casts it to `u32`, applies `u32::from_be` to convert to host
byte order, then constructs `std::net::Ipv4Addr::from(u32)` — a zero-`unsafe`
transformation once the raw integer is in hand.

**`c_char` to `String` conversion:** The helper `cchars_to_str` scans for the first
NUL byte with `Iterator::position`, extracts the prefix, casts each `c_char` byte to
`u8` via `.cast_unsigned()`, and passes the slice to `String::from_utf8_lossy` so that
any non-UTF-8 terminal names are replaced with `U+FFFD` rather than panicking.

---

### `utmpx_login` — [`src/bin/utmpx_login.rs`](src/bin/utmpx_login.rs)

**TLPI §40.3** | C source: [`utmpx_login.c`](https://man7.org/tlpi/code/online/dist/loginacct/utmpx_login.c.html)

Demonstrates the full login/logout record update cycle.  When a real login program
(e.g. `login(1)`) starts a user session it must:

1. Build a `USER_PROCESS` `utmpx` record and write it to utmp with `pututxline(3)`.
2. Append the same record to wtmp with `updwtmpx(3)`.
3. When the session ends, overwrite the utmp record with a `DEAD_PROCESS` record
   (same `ut_id` / `ut_line`, cleared `ut_user`, updated timestamp) and append to
   wtmp again.

This binary simulates exactly that sequence, sleeping between login and logout so that
`who(1)` can be run in another terminal to observe the live utmp entry.  Root
privileges are typically required to write `/var/run/utmp`.

**Crate usage:**

- `libc::pututxline(ut)` — searches the open utmpx file for a record whose `ut_id`
  matches the supplied record's `ut_id` and overwrites it; if no match is found a new
  record is appended.  Returns a pointer to the updated record on success, `NULL` on
  error.  Called with `std::ptr::from_ref(&ut)` to make the raw-pointer coercion
  explicit and lint-clean.

- `updwtmpx(wtmp_path, ut)` — **not exported by the `libc` crate for Linux/glibc**,
  so the binary declares it with an `unsafe extern "C"` block.  Appends the supplied
  record to the named wtmp file; the function does not return an error code (it silently
  ignores I/O failures, matching glibc behaviour).

- `libc::setutxent()` — must be called before each `pututxline` to reset the file
  position to the start; otherwise the search scan may miss an existing record.

- `libc::endutxent()` — closes the file descriptor after the final `pututxline`.

- `libc::ttyname(STDIN_FILENO)` — returns the path of the controlling terminal (e.g.
  `/dev/pts/3`).  The path is stripped of its `/dev/` prefix (5 chars) to produce
  `ut_line`, and further trimmed to 4 chars beyond position 8 for `ut_id`.

- `libc::time(null_mut())` — reads the current wall clock as a `time_t`.  The value
  is narrowed to `i32` (with `i32::MAX` saturation) because `ut_tv.tv_sec` is declared
  as `i32` in glibc headers for x86_64 due to `__WORDSIZE_TIME64_COMPAT32 = 1`.

- `libc::getpid()` — fills `ut_pid` with the current process's PID.

**Why `updwtmpx` is missing from `libc`:** The `libc` crate deliberately omits some
non-POSIX glibc extensions that are not universally available.  `updwtmpx` is a
glibc-specific function; the binary works around this by declaring it in a
`unsafe extern "C"` block, which is valid because glibc always exports the symbol on
Linux.

**Logout record construction:** The logout record reuses the same `utmpx` struct
(preserving `ut_line` and `ut_id` so `pututxline` can locate the matching utmp slot),
sets `ut_type = DEAD_PROCESS`, zeros `ut_user` with `ut_user.fill(0)`, and updates the
timestamp.  The kernel convention is that `DEAD_PROCESS` records have a blank username
so that `who(1)` does not show them as active sessions.

---

### `view_lastlog` — [`src/bin/view_lastlog.rs`](src/bin/view_lastlog.rs)

**TLPI §40.5** | C source: [`view_lastlog.c`](https://man7.org/tlpi/code/online/dist/loginacct/view_lastlog.c.html)

Reads `/var/log/lastlog` for each username given on the command line and prints the
most recent login time, terminal line, and source hostname.  The lastlog file is a
*sparse* flat binary file: each record is a fixed-size `struct lastlog` (292 bytes on
x86_64), and the record for UID `u` is at byte offset `u * 292`.  Because UIDs can be
sparse (e.g. service accounts have UIDs in the thousands), the file has holes for
unused UIDs — the kernel's sparse-file support means those gaps do not consume disk
blocks.

**Crate usage:**

- `libc::getpwnam(name)` — translates a username to a UID by searching the system
  password database (NSS-aware: consults `/etc/passwd`, LDAP, etc.).  Returns a pointer
  to a `passwd` struct in a *static buffer*; the UID is extracted immediately before
  any other library call could overwrite it.

- `libc::ctime_r(tv_sec, buf)` — formats `ll_time` as a human-readable string into a
  26-byte caller-supplied buffer.  Same thread-safe usage as in `dump_utmpx`.

**`struct Lastlog` — manual `repr(C)` definition:**

```rust
#[repr(C)]
struct Lastlog {
    ll_time: i32,      // int32_t on x86_64 (NOT time_t/i64)
    ll_line: [u8; 32], // terminal device name
    ll_host: [u8; 256], // source hostname
}
```

The struct is defined manually rather than via `libc` because the `libc` crate does not
expose `struct lastlog`.  The `#[repr(C)]` attribute guarantees the same layout as the
kernel file format.  A unit test asserts `size_of::<Lastlog>() == 292` to catch any
future layout regression.

**`ll_time` is `i32`, not `time_t`:** On x86_64 Linux, glibc sets
`__WORDSIZE_TIME64_COMPAT32 = 1`, which causes `ll_time` to be `int32_t` (32-bit) even
though `time_t` is 64-bit.  Using `i64` here would misalign `ll_line` and corrupt
every seek offset.  The value is widened to `libc::time_t` (i64) only when passed to
`ctime_r`.

**Sparse file seek arithmetic:** The seek offset is computed as
`u64::from(uid) * size_of::<Lastlog>() as u64`.  The `u64::from` cast (rather than
`as u64`) is required to satisfy the `clippy::cast_lossless` lint; `uid` is a `uid_t`
(u32), so the conversion is always lossless.

**Zero-copy struct read via `MaybeUninit`:** Rather than `#[derive(Default)]` or
zeroing the struct before reading, the binary allocates an uninitialised
`MaybeUninit<Lastlog>` and hands a raw byte slice to `std::io::Read::read`.  Only
after confirming that exactly `size_of::<Lastlog>()` bytes were read does it call
`assume_init()`.  This avoids a redundant zero-fill while remaining sound.

---

## Why `libc` throughout

Neither `rustix` nor `nix` 0.29 wraps the utmpx API (`getutxent`, `setutxent`,
`endutxent`, `pututxline`, `utmpxname`) or `updwtmpx`.  The `libc` crate exposes the
utmpx functions for Linux/glibc targets, with the exception of `updwtmpx` which must be
declared manually.  There is no maintained third-party Rust crate covering the full
login-accounting suite, so direct `libc` usage is the only viable approach.

The `lastlog` file format is also not abstracted by any crate; it is read as a plain
binary file using `std::fs::File` + `std::io::Seek` + `std::io::Read`, with the
`#[repr(C)]` struct layout pinned to the glibc/x86_64 definition.

---

## File paths

| File | Purpose |
|---|---|
| `/var/run/utmp` | Current active sessions (read/write; typically root-owned) |
| `/var/log/wtmp` | Append-only login/logout history |
| `/var/log/lastlog` | Sparse UID-indexed most-recent-login file |

## Running the examples

```bash
# Dump the live utmp file (no privileges needed for reading)
cargo run -p loginacct --bin dump_utmpx

# Dump the full wtmp history
cargo run -p loginacct --bin dump_utmpx -- /var/log/wtmp

# Write a simulated login/logout (requires write access to /var/run/utmp)
sudo cargo run -p loginacct --bin utmpx_login -- myuser 5

# Show last login times for specific users
cargo run -p loginacct --bin view_lastlog -- root $(whoami)
```

## Tests

```bash
cargo nextest run -p loginacct
```

Unit tests cover:
- `ut_type_name`: all named constants and the unknown-type fallback (`dump_utmpx`)
- `cchars_to_str` / `cchars_to_string`: NUL-terminated and full-buffer cases
- `copy_str_to_buf`: truncation and exact-fit cases (`utmpx_login`)
- `Lastlog` size assertion (292 bytes on x86_64) (`view_lastlog`)
- `nul_str`: empty buffer, partial fill, no-terminator cases
