# syslim — System Limits (TLPI §11)

Intro: `fpathconf(3)`/`pathconf(3)` for filesystem-dependent limits (`NAME_MAX`, `PATH_MAX`, `PIPE_BUF`), `sysconf(3)` for system-wide limits, indeterminate limit handling.

TLPI reference: Chapter 11 (§11). C source: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `t_fpathconf` — [`src/bin/t_fpathconf.rs`](src/bin/t_fpathconf.rs)

**TLPI §11.1** | C source: [`t_fpathconf.c`](https://man7.org/tlpi/code/online/dist/syslim/t_fpathconf.c.html)

Queries filesystem-dependent limits for a given path using `fpathconf(3)`. Unlike `sysconf(3)`, these limits are per-filesystem: the same system can report different `NAME_MAX` values for ext4 vs. tmpfs vs. procfs. An `Ok(None)` result means the limit is indeterminate — POSIX allows this to mean either "no enforced limit" or "the value is implementation-defined"; callers must handle it explicitly rather than treating zero as a sentinel.

**Crate usage:**
- `nix::unistd::fpathconf(fd, PathconfVar)` — wraps `fpathconf(2)` and maps the C convention (`-1` with `errno==0` → indeterminate) to `Ok(None)`, genuine errors to `Err`; safer than raw `libc::fpathconf` which conflates the two failure modes
- `nix::unistd::PathconfVar` — typed enum of `_PC_*` constants, preventing accidental use of wrong integer constants
- `rustix::fs::open` — opens the target path read-only to obtain a file descriptor for `fpathconf`

**Limits queried:**

| Constant | Meaning |
|---|---|
| `NAME_MAX` | Maximum filename component length (255 on most Linux filesystems) |
| `PATH_MAX` | Maximum full pathname length (4096 on most Linux filesystems) |
| `LINK_MAX` | Maximum hard-link count for a file |
| `CHOWN_RESTRICTED` | Non-zero if only root may change file ownership |
| `NO_TRUNC` | Non-zero if overlong names produce `ENAMETOOLONG` rather than silent truncation |

**Usage:** `t_fpathconf [file]` (defaults to `.` if no argument given)

---

### `t_sysconf` — [`src/bin/t_sysconf.rs`](src/bin/t_sysconf.rs)

**TLPI §11.1** | C source: [`t_sysconf.c`](https://man7.org/tlpi/code/online/dist/syslim/t_sysconf.c.html)

Queries system-wide runtime limits using `sysconf(3)`. These limits are system-global (not per-filesystem or per-path) and are determined at runtime rather than at compile time, because Linux kernels can be built with different values and some limits change between reboots. A return value of `-1` with `errno` unchanged means the limit is indeterminate (no enforced ceiling), which is distinct from an error.

**Crate usage:**
- `rustix::param::page_size()` — infallible, type-safe wrapper for `sysconf(_SC_PAGESIZE)`; no `unsafe` or errno checking needed
- `rustix::param::clock_ticks_per_second()` — infallible wrapper for `sysconf(_SC_CLK_TCK)`; avoids the `unsafe` block required for raw `libc::sysconf`
- `libc::sysconf` with `_SC_*` constants — used for limits not yet wrapped by rustix (`ARG_MAX`, `CHILD_MAX`, `OPEN_MAX`, `STREAM_MAX`, `NGROUPS_MAX`); the `-1` return is checked explicitly to distinguish indeterminate from error

**Limits queried:**

| Constant | Meaning |
|---|---|
| `PAGESIZE` | Memory page size in bytes (4096 on x86-64) |
| `CLK_TCK` | Clock ticks per second (100 on most Linux kernels) |
| `ARG_MAX` | Maximum combined size of `exec` argument list + environment |
| `CHILD_MAX` | Maximum simultaneous child processes the kernel will allow |
| `OPEN_MAX` | Maximum open file descriptors per process |
| `STREAM_MAX` | Maximum simultaneous open `stdio` streams |
| `NGROUPS_MAX` | Maximum number of supplementary groups per process |

**Usage:** `t_sysconf` (no arguments; prints all limits to stdout)
