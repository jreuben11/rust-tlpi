# procres — Process Resources (TLPI §36)

This crate implements the example programs from Chapter 36 of *The Linux Programming Interface*,
covering the two main process resource subsystems: **resource limits** (`getrlimit`/`setrlimit`,
`RLIMIT_*`) and **resource usage accounting** (`getrusage`, `RUSAGE_SELF`, `RUSAGE_CHILDREN`).

Every process carries a table of per-resource limit pairs (soft and hard). The soft limit is
the kernel-enforced ceiling on actual usage; the hard limit is the ceiling on the soft limit.
An unprivileged process may lower either limit or raise its own soft limit up to the current
hard limit, but only a process with `CAP_SYS_RESOURCE` may raise the hard limit. Limits are
inherited across `fork(2)` and preserved across `execve(2)`.

Resource usage counters are tracked by the kernel in the process's `task_struct`. `getrusage`
exposes them as a `struct rusage`, aggregating CPU time, memory, page fault counts, I/O
operations, and context-switch counts. When querying `RUSAGE_CHILDREN`, the kernel only
transfers a child's accounting data into the parent's accumulator at the moment the child is
reaped by a `wait`-family syscall.

TLPI reference: Chapter 36 (§36).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `print_rlimit` — [`src/bin/print_rlimit.rs`](src/bin/print_rlimit.rs)

**TLPI §36.2** | C source: [`print_rlimit.c`](https://man7.org/tlpi/code/online/dist/procres/print_rlimit.c.html)

Calls `getrlimit(2)` for every `RLIMIT_*` resource defined on Linux and prints both the soft
and hard values. When the value is `RLIM_INFINITY` (no limit), rustix represents it as `None`
in the `Rlimit` struct; otherwise it is `Some(u64)`. The output is equivalent to reading
`/proc/self/limits`, which the kernel synthesises from the same per-task data, and is useful
for auditing container or shell resource settings.

The 15 resources covered and what each limits:

| Resource | What the kernel enforces |
|---|---|
| `RLIMIT_AS` | Total virtual address space (bytes) for `mmap`, `brk`, stack growth |
| `RLIMIT_CORE` | Maximum core-dump file size; 0 disables core dumps |
| `RLIMIT_CPU` | CPU time (seconds); `SIGXCPU` at soft limit, `SIGKILL` at hard limit |
| `RLIMIT_DATA` | Initialised + uninitialised data + heap size via `brk`/`sbrk` |
| `RLIMIT_FSIZE` | Maximum file size; writes beyond this receive `SIGXFSZ` |
| `RLIMIT_LOCKS` | Combined `flock`/`lockf` file locks (deprecated; kernel ignores since 2.4.37) |
| `RLIMIT_MEMLOCK` | Bytes that may be locked into RAM via `mlock`/`mlockall` |
| `RLIMIT_MSGQUEUE` | Bytes used for POSIX message queues owned by this UID |
| `RLIMIT_NICE` | Maximum `nice` value that may be set without `CAP_SYS_NICE` |
| `RLIMIT_NOFILE` | Highest allowable file-descriptor number + 1 |
| `RLIMIT_NPROC` | Total processes/threads owned by this UID across all processes |
| `RLIMIT_RSS` | Resident set size (unimplemented by Linux; reported but not enforced) |
| `RLIMIT_RTPRIO` | Maximum real-time scheduling priority without `CAP_SYS_NICE` |
| `RLIMIT_SIGPENDING` | Maximum queued signals for this UID (`sigqueue`) |
| `RLIMIT_STACK` | Maximum stack segment size; `SIGSEGV` on overflow |

**Crate usage:**
- `rustix::process::getrlimit(Resource)` — wraps `getrlimit(2)` via a direct syscall.
  Returns a `rustix::process::Rlimit { current: Option<u64>, maximum: Option<u64> }` where
  `None` encodes `RLIM_INFINITY`. No `unsafe` is needed; rustix handles the raw `rlim64_t`
  conversion internally.
- `rustix::process::Resource` — a typed enum over the `RLIMIT_*` integer constants, preventing
  accidental use of the wrong integer.

---

### `print_rusage` — [`src/bin/print_rusage.rs`](src/bin/print_rusage.rs)

**TLPI §36.2 exercise** | C source: [`print_rusage.c`](https://man7.org/tlpi/code/online/dist/procres/print_rusage.c.html)

Calls `getrusage(RUSAGE_SELF)` and pretty-prints every field of `struct rusage`. At the point
this binary is called the process has done very little work, so most counters are near zero —
the pedagogical purpose is to know what fields are available and their units, not to observe
large values.

The `struct rusage` fields and their semantics:

| Field | Meaning |
|---|---|
| `ru_utime` / `ru_stime` | User-mode and kernel-mode CPU time consumed (timeval) |
| `ru_maxrss` | Peak resident set size in kilobytes (set at high-water mark) |
| `ru_ixrss` / `ru_idrss` / `ru_isrss` | Integral shared/unshared data/stack memory (historic; Linux always 0) |
| `ru_minflt` | Minor (soft) page faults: page found in page cache, no disk I/O |
| `ru_majflt` | Major (hard) page faults: page not in RAM, required disk read |
| `ru_nswap` | Swaps (historic; Linux always 0) |
| `ru_inblock` / `ru_oublock` | Block I/O operations (real disk reads/writes, not cached) |
| `ru_msgsnd` / `ru_msgrcv` | IPC messages sent/received (historic; Linux always 0) |
| `ru_nsignals` | Signals received (historic; Linux always 0) |
| `ru_nvcsw` / `ru_nivcsw` | Voluntary context switches (process blocked) vs involuntary (preempted) |

Several fields (`ixrss`, `idrss`, `isrss`, `nswap`, `msgsnd`, `msgrcv`, `nsignals`) are
always zero on Linux; they survive from BSD heritage and are maintained in the struct for
compatibility only.

**Crate usage:**
- `nix::sys::resource::getrusage(UsageWho::RUSAGE_SELF)` — wraps `getrusage(2)`. Returns a
  `nix::sys::resource::Usage` wrapper that exposes typed methods for every `rusage` field.
  Used here rather than `rustix` because rustix does not wrap `getrusage` with full field
  accessors at this version.
- `nix::sys::time::TimeValLike::num_microseconds()` — converts the `timeval` struct's
  `tv_sec + tv_usec` fields into a single `i64` microsecond count, which is then divided by
  1e6 to get seconds as `f64`. The `#[allow(clippy::cast_precision_loss)]` annotation is
  required because `i64 as f64` can lose precision for values beyond 2^52 microseconds
  (~4500 hours of CPU time), which is not a practical concern here.

---

### `rusage` — [`src/bin/rusage.rs`](src/bin/rusage.rs)

**TLPI §36.2 exercise** | C source: [`rusage.c`](https://man7.org/tlpi/code/online/dist/procres/rusage.c.html)

Forks a child, execs the command given on the command line via `execvp`, waits for the child
to finish, and then prints `getrusage(RUSAGE_CHILDREN)`. This demonstrates the critical
semantic: `RUSAGE_CHILDREN` returns aggregated stats only for **reaped** descendants. While
the child is running, or if the parent never calls `wait`, the `rusage` struct remains zeroed.

The sequence is:
1. `fork(2)` — creates child process (inherits address space copy-on-write)
2. In child: `execvp(3)` — replaces the child's image with the target command
3. In parent: `wait(2)` — blocks until the child exits; the kernel atomically adds the child's
   `task_struct` accounting data to the parent's `RUSAGE_CHILDREN` accumulator
4. `getrusage(RUSAGE_CHILDREN)` — now reflects the command's actual CPU time and memory usage

This pattern is how shells and build systems measure the cost of subprocesses.

**Crate usage:**
- `nix::unistd::fork()` — wraps `fork(2)`. Returns `ForkResult::Parent { child: Pid }` in
  the parent and `ForkResult::Child` in the child. The `unsafe` block is required because
  `fork` in a multi-threaded program is unsafe (only the calling thread is duplicated; other
  threads and their locks are not); the comment documents that the program is single-threaded
  at this point.
- `nix::unistd::execvp(&CStr, &[&CStr])` — wraps `execvp(3)`, which searches `PATH` for the
  command. Arguments are `CString` to satisfy the null-terminated C string contract.
- `nix::sys::wait::wait()` — wraps `wait(2)`. Blocks until any child changes state. The
  parent must call this before `RUSAGE_CHILDREN` is populated.
- `nix::sys::resource::getrusage(UsageWho::RUSAGE_CHILDREN)` — reads accumulated child stats.
- `nix::sys::time::TimeValLike` — converts `timeval` to microseconds for display.

---

### `rusage_wait` — [`src/bin/rusage_wait.rs`](src/bin/rusage_wait.rs)

**TLPI §36.1 exercise** | C source: [`rusage_wait.c`](https://man7.org/tlpi/code/online/dist/procres/rusage_wait.c.html)

Isolates and makes observable the exact moment `RUSAGE_CHILDREN` becomes non-zero: it forks a
child that spins for `NSECS=3` seconds burning CPU, signals the parent when done, then the
parent prints usage **before** and **after** calling `wait(2)`. The before-reading is always
zero; the after-reading reflects the child's CPU burn.

The design requires careful signal synchronisation to avoid a race condition:
1. `SIGUSR1` is blocked in the parent **before** `fork`, so the child cannot deliver it before
   the parent reaches `sigsuspend`. Without this block, if the child runs first and signals
   before the parent calls `sigsuspend`, the signal would be delivered to the default handler
   (which terminates the process) or lost.
2. The child spins (`while elapsed < NSECS`) to generate measurable user-mode CPU time.
3. The child calls `kill(getppid(), SIGUSR1)` then `_exit(0)`.
4. The parent's `sigsuspend` atomically unblocks `SIGUSR1` and suspends; when the signal
   arrives the registered handler runs (just returns) and `sigsuspend` returns.
5. A 2-second `sleep` gives the child time to complete `_exit` after sending the signal.
6. `RUSAGE_CHILDREN` is read before `wait` (zeroed), then after `wait` (populated).

The use of `libc::_exit` (instead of `std::process::exit` or returning from `main`) is
intentional: `_exit(2)` bypasses all `atexit` handlers and stdio buffer flushes in the child,
which is the correct practice after `fork` when the child will not return through the normal
path. Using `std::process::exit` would run Rust's own cleanup, potentially double-flushing
I/O buffers shared with the parent.

**Crate usage:**
- `nix::sys::signal::sigaction` — installs a `SIGUSR1` handler. `SigAction::new` takes a
  `SigHandler::Handler(fn)`, `SaFlags`, and a signal mask for the handler's execution context.
  The handler is `extern "C"` to ensure it has C calling convention, which is required for
  signal handlers on Linux.
- `nix::sys::signal::sigprocmask(SIG_BLOCK, ...)` — adds `SIGUSR1` to the process signal
  mask before `fork`, preventing premature delivery.
- `nix::sys::signal::SigSet::suspend()` — wraps `sigsuspend(2)`. Atomically replaces the
  signal mask with an empty set and suspends the process. When `SIGUSR1` arrives, the handler
  runs, and `sigsuspend` returns, restoring the original mask. This is the only race-free way
  to wait for a specific signal.
- `nix::unistd::fork()` — see `rusage` above.
- `nix::unistd::getpid()` / `getppid()` — typed `Pid` returns wrapping the `getpid(2)` /
  `getppid(2)` syscalls; the child uses `getppid()` to address `kill(2)` to the parent.
- `nix::sys::wait::wait()` — reaps the child; triggers `RUSAGE_CHILDREN` transfer.
- `nix::sys::resource::getrusage(UsageWho::RUSAGE_CHILDREN)` — queried twice to show the
  before/after contrast.
- `libc::_exit(libc::EXIT_SUCCESS)` — used in the child after sending the signal; bypasses
  Rust and C runtime cleanup that must not run in a post-`fork` child that will not `exec`.

---

### `rlimit_nproc` — [`src/bin/rlimit_nproc.rs`](src/bin/rlimit_nproc.rs)

**TLPI §36.3** | C source: [`rlimit_nproc.c`](https://man7.org/tlpi/code/online/dist/procres/rlimit_nproc.c.html)

Demonstrates `RLIMIT_NPROC` enforcement: sets the soft (and optionally hard) limit on the
number of processes owned by this UID, then forks in a loop until `fork(2)` returns `EAGAIN`,
printing the child PID at each successful fork.

`RLIMIT_NPROC` is a UID-wide limit, not a per-process limit. It counts all processes
(including threads) owned by the same real UID across the entire system. This means the
failure count may be lower than the set limit if other processes owned by the same UID are
already running (e.g. in a shared login session). Each child calls `_exit` immediately; the
parent does not `wait`, so children become zombies — but zombie processes still count against
`RLIMIT_NPROC` until reaped. On modern Linux systems running as root or inside a user
namespace, the limit interacts with the user namespace's own process table.

Limit values are parsed from the command line: the string `"i"` maps to `None` (infinity,
encoding `RLIM_INFINITY`); any other string is parsed as a decimal `u64`. The `format_limit`
helper renders the soft field for display.

**Crate usage:**
- `rustix::process::setrlimit(Resource, Rlimit)` — wraps `setrlimit(2)`. Accepts
  `Rlimit { current: Option<u64>, maximum: Option<u64> }`. Returns an `Errno` error if
  the calling process is unprivileged and tries to set the soft limit above the current hard
  limit, or tries to raise the hard limit.
- `rustix::process::getrlimit(Resource)` — reads the current `RLIMIT_NPROC` value before
  and after `setrlimit`, to confirm the change.
- `nix::unistd::fork()` — in the fork loop. When `RLIMIT_NPROC` is exhausted, `fork(2)`
  returns `EAGAIN`; nix wraps this as `Err(Errno::EAGAIN)`, which the `match` arm catches
  and prints, then breaks the loop.
- `libc::_exit(libc::EXIT_SUCCESS)` — each child exits immediately without running Rust
  cleanup, preventing children from accidentally forking again.

---

## Relationship between the binaries

```
Resource Limits                   Resource Usage
(what a process may consume)      (what a process has consumed)

print_rlimit                       print_rusage
  getrlimit × 15 resources           getrusage(RUSAGE_SELF)

rlimit_nproc                       rusage
  setrlimit(RLIMIT_NPROC)            fork + exec + wait
  fork loop → EAGAIN                 getrusage(RUSAGE_CHILDREN)

                                   rusage_wait
                                     fork + CPU burn
                                     sigsuspend synchronisation
                                     RUSAGE_CHILDREN before/after wait
```

The limits side (`print_rlimit`, `rlimit_nproc`) interacts with the `setrlimit(2)` /
`getrlimit(2)` family and the kernel's per-UID resource accounting tables. The usage side
(`print_rusage`, `rusage`, `rusage_wait`) uses `getrusage(2)` to read the `task_struct`
accounting data that the kernel accumulates during process execution.

---

## References

- TLPI book: https://man7.org/tlpi/
- C source listings by chapter: https://man7.org/tlpi/code/online/all_files_by_chapter.html
- `getrlimit(2)` man page: https://man7.org/linux/man-pages/man2/getrlimit.2.html
- `getrusage(2)` man page: https://man7.org/linux/man-pages/man2/getrusage.2.html
- `setrlimit(2)` man page: https://man7.org/linux/man-pages/man2/setrlimit.2.html
- `fork(2)` man page: https://man7.org/linux/man-pages/man2/fork.2.html
- `wait(2)` man page: https://man7.org/linux/man-pages/man2/wait.2.html
- `/proc/self/limits` pseudo-file: https://man7.org/linux/man-pages/man5/proc.5.html
