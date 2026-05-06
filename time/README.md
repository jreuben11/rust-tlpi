# time — Time and Clocks (TLPI §10)

This crate contains Rust ports of the TLPI Chapter 10 example programs covering
calendar time, broken-down time (`struct tm`), timezone/DST handling, clock sources,
CPU process times, and formatted time parsing/printing.

Key concepts: seconds since the Unix epoch (1970-01-01 00:00:00 UTC), the
`struct tm` broken-down-time representation, the POSIX `clock_gettime(2)` family,
`strftime(3)`/`strptime(3)` formatting, `mktime(3)` epoch conversion, and
`times(2)` per-process CPU accounting.

TLPI reference: Chapter 10 — "Time" (§10).  
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>  
Book home: <https://man7.org/tlpi/>

---

## Why `libc` instead of `rustix`/`nix` for time formatting

Several functions in this chapter have no equivalent in `rustix` or `nix`:

| Function | Why `libc` is required |
|---|---|
| `libc::localtime_r` | No rustix/nix wrapper; reads `TZ`/`/etc/localtime` to convert epoch → broken-down local time |
| `libc::gmtime_r` | No rustix/nix wrapper; UTC-only variant of the above |
| `libc::strftime` | No rustix/nix wrapper; formats `struct tm` → string using printf-style specifiers |
| `libc::strptime` | No rustix/nix wrapper; parses formatted string → `struct tm` (inverse of `strftime`) |
| `libc::mktime` | No rustix/nix wrapper; normalises `struct tm` fields and returns epoch seconds |
| `libc::times` | No rustix/nix wrapper; returns per-process CPU tick counts |
| `libc::sysconf(_SC_CLK_TCK)` | No rustix/nix wrapper; returns the tick rate used by `times(2)` |

The reentrant `_r` variants (`gmtime_r`, `localtime_r`) are always preferred over
`gmtime`/`localtime` because the non-reentrant versions return a pointer to a
process-global static buffer, which is not safe in multi-threaded code.

`rustix::time::clock_gettime` and `rustix::time::clock_settime` *are* available and
are used wherever possible (`curr_time`, `calendar_time`, `show_time`, `t_stime`).

---

## Binaries

### `curr_time` — [`src/bin/curr_time.rs`](src/bin/curr_time.rs)

**TLPI §10.1** | C source: [`curr_time.c`](https://man7.org/tlpi/code/online/dist/time/curr_time.c.html)

Reads both `CLOCK_REALTIME` and `CLOCK_MONOTONIC` via `clock_gettime(2)` and
prints the raw seconds/nanoseconds of each.

**Linux clock sources:**

- `CLOCK_REALTIME` — the wall-clock time: seconds elapsed since the Unix epoch
  (1970-01-01 00:00:00 UTC).  This clock *can* jump forward or backward if the
  system administrator sets it, or if NTP slews it.  It is the right choice for
  recording timestamps that need to be correlated with real-world time.
- `CLOCK_MONOTONIC` — a monotonically increasing counter that starts at some
  boot-relative epoch and never goes backward.  It is not affected by `clock_settime`
  or NTP adjustments.  It is the right choice for measuring elapsed durations
  (timeouts, benchmarks, rate calculations).

`clock_gettime(2)` was introduced in POSIX.1-2001 and supersedes the older
`gettimeofday(2)`, which only provides microsecond precision and conflates the two
concerns above into a single API.

**Crate usage:**
- `rustix::time::clock_gettime(ClockId::Realtime)` — wraps `clock_gettime(CLOCK_REALTIME, ...)`;
  returns a `Timespec` with `tv_sec` (seconds) and `tv_nsec` (nanoseconds).
- `rustix::time::clock_gettime(ClockId::Monotonic)` — wraps `clock_gettime(CLOCK_MONOTONIC, ...)`.

---

### `calendar_time` — [`src/bin/calendar_time.rs`](src/bin/calendar_time.rs)

**TLPI §10.1** | C source: [`calendar_time.c`](https://man7.org/tlpi/code/online/dist/time/calendar_time.c.html)

Demonstrates the full time-representation conversion chain used throughout POSIX
programs: epoch seconds → UTC broken-down time → local broken-down time → formatted
string → round-trip back to epoch via `mktime`.

**Conversion chain:**

```
clock_gettime(CLOCK_REALTIME)
        │
        ▼  tv_sec (time_t)
  gmtime_r(t)          → struct tm (UTC)   → strftime → "2024-03-15 14:30:00"
  localtime_r(t)       → struct tm (local) → strftime → "2024-03-15 09:30:00 EST"
        │
        ▼
  mktime(local tm)     → time_t (epoch) — normalises fields, sets tm_wday/tm_yday
```

**`struct tm` field conventions (important offsets):**

| Field | Range | Note |
|---|---|---|
| `tm_year` | years since 1900 | Add 1900 to get calendar year |
| `tm_mon` | 0–11 | 0 = January |
| `tm_mday` | 1–31 | Day of month |
| `tm_hour` | 0–23 | |
| `tm_min` | 0–59 | |
| `tm_sec` | 0–60 | 60 is permitted for leap seconds |
| `tm_isdst` | -1, 0, 1 | Negative = unknown; `mktime` normalises this |
| `tm_wday` | 0–6 | 0 = Sunday; set by `mktime` |
| `tm_yday` | 0–365 | Day of year; set by `mktime` |

**Timezone handling:** `localtime_r` consults the `TZ` environment variable first; if
absent, it reads `/etc/localtime` (a compiled `tzdata` binary).  The timezone database
handles DST transitions, leap seconds (in the `right/` zones), and historical offset
changes.

**Crate usage:**
- `rustix::time::clock_gettime(ClockId::Realtime)` — reads `CLOCK_REALTIME`.
- `libc::gmtime_r(&t, &mut tm)` — converts `time_t` to UTC `struct tm` in a
  caller-supplied buffer (reentrant).
- `libc::localtime_r(&t, &mut tm)` — converts `time_t` to local `struct tm`,
  applying timezone rules.
- `libc::strftime(buf, size, fmt, &tm)` — formats `struct tm` using printf-style
  format codes; `%Z` expands to the timezone abbreviation, `%z` to the numeric offset.
- `libc::mktime(&mut tm)` — normalises `struct tm` fields (e.g. `tm_sec=70` becomes
  `tm_sec=10, tm_min+=1`), populates `tm_wday`/`tm_yday`, and returns epoch seconds.

---

### `show_time` — [`src/bin/show_time.rs`](src/bin/show_time.rs)

**TLPI §10.2** | C source: [`show_time.c`](https://man7.org/tlpi/code/online/dist/time/show_time.c.html)

Reads `CLOCK_REALTIME`, converts to local broken-down time with `localtime_r`, and
formats the result with `strftime` using a format string supplied on the command line
(default: `%Y-%m-%d %H:%M:%S %Z`).

Illustrates the standard idiom for printing the current local time in any desired
format, the pattern used in nearly every TLPI example program that needs a timestamp.

**`strftime` format specifiers used by default:**

| Specifier | Expands to |
|---|---|
| `%Y` | 4-digit year |
| `%m` | Month 01–12 |
| `%d` | Day 01–31 |
| `%H` | Hour 00–23 |
| `%M` | Minute 00–59 |
| `%S` | Second 00–60 |
| `%Z` | Timezone abbreviation (e.g. `UTC`, `EST`, `CET`) |

**Usage:** `show_time [format]`  
Example: `show_time "%A, %B %d %Y %T %z"`

**Crate usage:**
- `rustix::time::clock_gettime(ClockId::Realtime)` — reads current wall-clock time.
- `libc::localtime_r(&t, &mut tm)` — converts to local broken-down time.
- `libc::strftime(buf, size, fmt, &tm)` — formats the result; returns the number of
  bytes written (not counting the NUL terminator).
- `anyhow` — propagates errors from `localtime_r` (null return) and invalid format
  string argument.

---

### `strtime` — [`src/bin/strtime.rs`](src/bin/strtime.rs)

**TLPI §10.3** | C source: [`strtime.c`](https://man7.org/tlpi/code/online/dist/time/strtime.c.html)

Demonstrates `strptime(3)`, the inverse of `strftime`: parses a formatted time string
according to a format pattern and fills a `struct tm` with the result.  Prints each
`struct tm` field individually, and reports any unparsed tail of the input string.

**Key `strptime` semantics:**

- The return value is a pointer to the first character *not* consumed by the parse.
  A non-null return does **not** guarantee the entire input was consumed.
- A null return indicates a parse failure.
- Fields in `struct tm` that are not covered by the format retain their initial values;
  zero-initialising the struct before the call is the safe practice.
- `strptime` does **not** populate `tm_wday` or `tm_yday`; call `mktime(3)` afterwards
  to normalise and fill those derived fields.

**Usage:** `strtime time-string format`  
Example: `strtime "2024-03-15 14:30:00" "%Y-%m-%d %H:%M:%S"`

**Crate usage:**
- `libc::strptime(input, fmt, &mut tm)` — parses `input` according to `fmt` into `tm`;
  returns pointer to remaining input or null on failure.
- `libc::tm` — the C broken-down-time struct; fields use the offset conventions noted
  in `calendar_time` above (`tm_year` is years since 1900, `tm_mon` is 0-based).
- `anyhow` — returns a typed error when `strptime` returns null or argument conversion fails.

---

### `process_time` — [`src/bin/process_time.rs`](src/bin/process_time.rs)

**TLPI §10.6** | C source: [`process_time.c`](https://man7.org/tlpi/code/online/dist/time/process_time.c.html)

Measures per-process CPU consumption using `times(2)`.  Burns CPU in user mode
(arithmetic loop), then reads `times` before and after to report user time, system
time, and total CPU time in seconds.

**`times(2)` accounting model:**

`times(2)` fills a `struct tms` with four tick counters:

| Field | Meaning |
|---|---|
| `tms_utime` | CPU ticks spent in user mode by this process |
| `tms_stime` | CPU ticks spent in kernel mode (system calls) by this process |
| `tms_cutime` | User-mode ticks of all waited-for children (accumulated after `wait`) |
| `tms_cstime` | Kernel-mode ticks of all waited-for children |

Divide by `CLK_TCK` (obtained via `sysconf(_SC_CLK_TCK)`, typically 100 on Linux) to
convert tick counts to seconds.

**Distinction from wall-clock time:**  On a multi-core machine, user-mode CPU time can
exceed elapsed wall-clock time when multiple threads or processes run in parallel and
each accumulates its own tick count.

**Distinction from `clock_gettime(CLOCK_PROCESS_CPUTIME_ID)`:**  `CLOCK_PROCESS_CPUTIME_ID`
(POSIX.1-2001) is the modern nanosecond-precision alternative to `times`.  `times(2)`
predates POSIX and uses the coarser tick-based resolution, but the `tms` struct's
per-child split remains useful for process-accounting purposes.

**Crate usage:**
- `libc::times(&mut tms)` — syscall wrapper filling a `struct tms`; also returns the
  elapsed ticks since an arbitrary epoch as its return value (rarely used directly).
- `libc::sysconf(libc::_SC_CLK_TCK)` — queries the kernel's tick rate; the result is
  a `c_long` cast to `f64` for the division.
- `libc::tms` — the C struct holding the four tick-count fields.

---

### `t_stime` — [`src/bin/t_stime.rs`](src/bin/t_stime.rs)

**TLPI §10.1** | C source: [`t_stime.c`](https://man7.org/tlpi/code/online/dist/time/t_stime.c.html)

Demonstrates `clock_settime(CLOCK_REALTIME)`, the modern syscall for adjusting the
system realtime clock.  Reads the current time, sets the clock to the epoch value
supplied on the command line, then reads the new time to confirm the change.

**Capability requirement:** `clock_settime(CLOCK_REALTIME)` requires the
`CAP_SYS_TIME` Linux capability.  The call fails with `EPERM` for unprivileged
processes.  The capability can be granted without full root with:
```
setcap cap_sys_time+ep t_stime
```

**Why not `stime(2)`:** `stime(2)` is the legacy POSIX.1 API that only accepts
one-second precision; it was removed in Linux 3.17.  `clock_settime(2)` accepts
a `struct timespec` for nanosecond precision and works on any clock source, not just
`CLOCK_REALTIME`.

**Production practice:** NTP and `chrony` use `adjtimex(2)` / `adjtime(3)` (the
"slew" interface) rather than `clock_settime` to make gradual, continuous corrections
that avoid clock discontinuities.  A sudden backward jump from `clock_settime` can
cause programs relying on `CLOCK_REALTIME` to experience negative time intervals,
which can corrupt logs, certificates, and Kerberos tickets.

**Warning:** Run only in an isolated VM or container — the change affects all processes
on the host.

**Usage:** `t_stime seconds-since-epoch`  
Example: `t_stime 1710505800`

**Crate usage:**
- `rustix::time::clock_gettime(ClockId::Realtime)` — reads the clock before and after.
- `rustix::time::clock_settime(ClockId::Realtime, Timespec { tv_sec, tv_nsec: 0 })` —
  wraps `clock_settime(CLOCK_REALTIME, ...)` safely; returns `EPERM` as an error value
  rather than setting `errno`.
- `anyhow` — propagates parse errors for the CLI argument and the `EPERM` case.

---

## Clock comparison table

| Clock ID | Settable | Monotonic | Resolution | Typical use |
|---|---|---|---|---|
| `CLOCK_REALTIME` | Yes (CAP_SYS_TIME) | No | ns | Wall-clock timestamps |
| `CLOCK_MONOTONIC` | No | Yes | ns | Elapsed durations, timeouts |
| `CLOCK_PROCESS_CPUTIME_ID` | No | Yes | ns | Per-process CPU profiling |
| `CLOCK_THREAD_CPUTIME_ID` | No | Yes | ns | Per-thread CPU profiling |
| `CLOCK_TAI` | No | No | ns | TAI time (no leap-second smearing) |
| `CLOCK_BOOTTIME` | No | Yes (includes suspend) | ns | Duration since boot incl. sleep |

`CLOCK_TAI` (International Atomic Time) differs from `CLOCK_REALTIME` by the current
UTC–TAI offset (37 seconds as of 2017).  Unlike `CLOCK_REALTIME`, `CLOCK_TAI` does not
insert or repeat a second at a leap-second event; it is the right choice for systems
that must maintain a strictly linear timescale (e.g. financial infrastructure,
telecommunications).

---

## Dependencies

```toml
[dependencies]
anyhow      = { workspace = true }   # error propagation in binaries
rustix      = { workspace = true }   # clock_gettime, clock_settime
libc        = { workspace = true }   # gmtime_r, localtime_r, strftime, strptime,
                                     # mktime, times, sysconf(_SC_CLK_TCK)
nix         = { workspace = true }   # available but not required by this chapter
tlpi_common = { path = "../tlpi_common" }
```
