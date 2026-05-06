# pidfd — PID File Descriptors (TLPI §22 supplement / Linux 5.x)

PID file descriptors (`pidfd`) are a family of Linux 5.x syscalls that replace raw PID
numbers with stable file descriptors when referring to processes.  A raw PID is a 32-bit
integer recycled after process exit; any code that stores a PID and later acts on it
(signals, `/proc` reads, fd duplication) is subject to a time-of-check/time-of-use (TOCTOU)
race against PID reuse.  A pidfd closes this race: it is an `O_CLOEXEC` file descriptor
bound to a specific process *instance*, not just a number.  The descriptor remains
meaningful until closed, regardless of whether the process has exited and its PID has been
reused.

Key syscalls in this family:

| Syscall | Kernel version | Purpose |
|---|---|---|
| `pidfd_open(2)` | Linux 5.3 | Open a pidfd for an existing process |
| `pidfd_send_signal(2)` | Linux 5.1 | Race-free signal delivery via pidfd |
| `pidfd_getfd(2)` | Linux 5.6 | Duplicate a fd from another process via pidfd |
| `process_madvise(2)` | Linux 5.10 | Cross-process memory advice via pidfd |
| `clone3(2)` + `CLONE_PIDFD` | Linux 5.3 | Atomically obtain a pidfd for a newly-spawned child |

TLPI reference: Chapter 22 supplement (Linux 5.x process management extensions).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI book: https://man7.org/tlpi/

---

## Binaries

### `pidfd_open` — [`src/bin/pidfd_open.rs`](src/bin/pidfd_open.rs)

**Linux 5.3 pidfd API** | C source: `pidfd_open_demo.c`

Demonstrates the fundamental `pidfd_open(2)` syscall — the entry point for all pidfd
operations on *existing* processes.  The program obtains a pidfd for the given PID (or
for itself when no argument is supplied) and immediately exercises the descriptor by
sending `SIGCONT` through it, confirming the fd is live and correctly bound.

`pidfd_open(2)` returns a new file descriptor in `O_CLOEXEC` mode.  The descriptor refers
to the exact process instance that existed at the time of the call.  If that process exits
and the PID is subsequently assigned to a different process, operations on the existing
pidfd return `ESRCH` — the descriptor is not silently redirected to the new owner.  The
pidfd can be passed to `poll(2)` or `epoll(2)` (it becomes readable when the process exits),
sent over a Unix socket via `SCM_RIGHTS`, or used with any other pidfd syscall.

`SIGCONT` is chosen as the test signal because delivering it to an already-running process
is a no-op — the process continues running without interruption.

**Crate usage:**

- `rustix::process::pidfd_open(pid, PidfdFlags)` — wraps `pidfd_open(2)`.  Returns a
  typed `OwnedFd`; the kernel allocates the lowest available fd number.  `PidfdFlags` is
  currently empty (no stable flags defined in Linux 6.x UAPI).

- `rustix::process::pidfd_send_signal(&pidfd, Signal)` — wraps `pidfd_send_signal(2)`.
  Delivers the signal to the process identified by the fd, not by PID; see the
  `pidfd_send_signal` binary below for the full race analysis.

- `rustix::process::getpid()` — returns the calling process's `Pid` as a typed wrapper,
  used as the default target when no PID argument is given.

- `rustix::process::Pid` / `Signal` / `PidfdFlags` — typed wrappers that prevent passing
  raw `i32` values in the wrong argument position.

**Usage:**

```
pidfd_open [pid]
```

---

### `pidfd_send_signal` — [`src/bin/pidfd_send_signal.rs`](src/bin/pidfd_send_signal.rs)

**Linux 5.1 race-free signalling** | C source: `pidfd_send_signal.c`

Demonstrates the core motivation for the pidfd API: eliminating the PID-reuse race in
signal delivery.

The traditional `kill(pid, sig)` syscall sequence has an inherent TOCTOU race:

1. Caller decides to signal PID 1234.
2. Process 1234 exits.
3. The kernel recycles PID 1234 for an unrelated new process.
4. `kill(1234, SIGTERM)` is called — the signal goes to the wrong process.

This race is not theoretical.  Container runtimes and process supervisors that manage
hundreds of short-lived processes per second encounter it regularly.

`pidfd_send_signal(2)` replaces the PID with a *file descriptor* obtained earlier.  The
kernel checks at signal-delivery time that the fd still refers to the original process
instance (via generation counter comparison in the kernel's `pid` struct).  If the original
process has exited, the call returns `ESRCH` rather than silently signalling an unrelated
process.

The program parses a PID and a POSIX signal number from the command line, calls
`pidfd_open(2)` to acquire the fd, then calls `pidfd_send_signal(2)`.

**Crate usage:**

- `rustix::process::pidfd_open` / `pidfd_send_signal` — same rustix wrappers as above.

- `rustix::process::Signal::from_named_raw(i32)` — converts a numeric signal number (1–31)
  to a typed `Signal`.  Returns `None` for real-time signal numbers or out-of-range values;
  RT signals (`SIGRTMIN`..`SIGRTMAX`) are not handled.

**Usage:**

```
pidfd_send_signal <pid> <signal-num>
```

---

### `pidfd_getfd` — [`src/bin/pidfd_getfd.rs`](src/bin/pidfd_getfd.rs)

**Linux 5.6 cross-process fd duplication** | C source: `pidfd_getfd.c`

Demonstrates `pidfd_getfd(2)`, which installs a duplicate of an open file descriptor from
a *target* process into the calling process's own file-descriptor table.

Conceptually this is similar to passing a file descriptor over a Unix socket with
`SCM_RIGHTS`, but with a key difference: it requires no cooperation from the target process
and no pre-established socket connection.  The calling process only needs *ptrace access* to
the target, which means either:

- `CAP_SYS_PTRACE` capability, or
- Same UID with no Yama LSM (`/proc/sys/kernel/yama/ptrace_scope`) restrictions.

This makes `pidfd_getfd(2)` particularly useful for debuggers (GDB, strace), container
runtimes, and monitoring agents that need to inspect or inherit file descriptors from
processes they manage.

The program opens a pidfd for the target (defaulting to self) and duplicates fd 1 (stdout)
by default, printing the new fd number.  The new fd shares the same open-file-description as
the source (same offset, flags, underlying file), exactly like `dup(2)`.

**Crate usage:**

- `rustix::process::pidfd_getfd(&pidfd, ForeignRawFd, PidfdGetfdFlags)` — wraps
  `pidfd_getfd(2)`.  `ForeignRawFd` is a rustix newtype for a raw fd number belonging to
  another process; it avoids accidentally passing an fd from the calling process's own table.
  `PidfdGetfdFlags` is currently empty (reserved for future kernel use).  Returns an
  `OwnedFd` in the calling process's table.

- `rustix::process::pidfd_open` — acquires the pidfd for the target process, as above.

- `std::os::fd::AsRawFd::as_raw_fd()` — used to print the allocated fd number of the newly
  duplicated descriptor.

**Usage:**

```
pidfd_getfd [pid [target-fd]]
```

---

### `process_madvise` — [`src/bin/process_madvise.rs`](src/bin/process_madvise.rs)

**Linux 5.10 cross-process memory advice** | C source: `process_madvise.c`

Demonstrates `process_madvise(2)`, which extends `madvise(2)` to target another process
identified by a pidfd.  This is a core primitive used by Linux out-of-memory managers such
as `systemd-oomd` and Android's Low Memory Killer Daemon (LMKD) to influence the kernel's
page reclaim decisions for processes under memory pressure — without modifying or pausing
the target.

The two most relevant advice values are:

- `MADV_COLD` (20): marks the specified pages as unlikely to be accessed soon; the reclaimer
  deprioritises evicting other pages and will prefer these.
- `MADV_PAGEOUT` (21): requests immediate swap-out of the specified pages, freeing physical
  memory now rather than waiting for reclaim pressure.

Cross-process use requires `CAP_SYS_NICE` (to lower another process's effective priority)
plus ptrace access to the target.

The program passes a zero-length `iovec` (no specific address range) purely to test that the
syscall number is reachable on the running kernel.  Kernels may return `EINVAL` for
`vlen=0` rather than silently succeeding; the program treats either `EINVAL` or `EPERM` as
confirmation that the syscall is present and functional.

**Why `libc::syscall` is used here:**

Neither `rustix` (as of Linux 6.x) nor `nix` 0.29 provides a wrapper for
`process_madvise(2)`.  The syscall was added in Linux 5.10 but is absent from both crates'
stable APIs.  The raw `libc::syscall(SYS_process_madvise, ...)` pattern is the standard
escape hatch for newly-added Linux syscalls not yet covered by higher-level crates.  When a
wrapper becomes available in `rustix`, `libc::syscall` should be replaced.

**Crate usage:**

- `rustix::process::pidfd_open` — obtains the pidfd for the target process.

- `libc::syscall(libc::SYS_process_madvise, fd, iov_ptr, vlen, advice, flags)` — raw syscall
  invocation.  The syscall takes:
  - `fd`: the pidfd (raw `c_int` extracted via `.as_raw_fd()`);
  - `iovec *`: pointer to array of virtual-address ranges to advise;
  - `vlen`: number of `iovec` elements;
  - `advice`: the `MADV_*` hint constant;
  - `flags`: reserved, must be 0.

- `libc::iovec` — C struct with `iov_base: *mut c_void` and `iov_len: size_t`; used here
  with a null base and zero length.

- `libc::MADV_COLD` — the advice constant (20); defined in `<sys/mman.h>`.

**Usage:**

```
process_madvise [pid]
```

---

### `clone3_pidfd` — [`src/bin/clone3_pidfd.rs`](src/bin/clone3_pidfd.rs)

**Linux 5.3 atomic fork + pidfd** | C source: `clone3_pidfd.c`

Demonstrates the only fully race-free way to obtain a pidfd for a child process:
`clone3(2)` with the `CLONE_PIDFD` flag.

The naive approach — `fork(2)` followed by `pidfd_open(2)` — has a small but real race
window: between the `fork` returning the child's PID and `pidfd_open` being called, the
child may exit and the kernel may reuse its PID.  `pidfd_open` would then bind a pidfd to
the *wrong* process.

`clone3(2)` with `CLONE_PIDFD` eliminates this race atomically: the kernel fills in the
`pidfd` field of the `clone_args` struct with a valid file descriptor for the child
*before* returning to the parent.  There is no window between creation and fd assignment.

`clone3(2)` is the successor to `clone(2)` and takes a single extensible `clone_args`
struct rather than a long list of positional arguments, making it easier to add new flags
in future kernel versions without API churn.

**Why `libc::syscall(SYS_clone3)` is used:**

No stable Rust crate wraps `clone3(2)`.  The `nix` crate wraps the older `clone(2)` via
`nix::sched::clone`, but `clone3` with its `clone_args` struct is absent.  The raw syscall
pattern is therefore required.  The `libc::clone_args` struct is defined in the `libc` crate
with the correct `#[repr(C)]` layout matching the kernel UAPI header `<linux/sched.h>`.

After the child exits and `waitpid(2)` reaps the zombie, dropping the `OwnedFd` closes the
pidfd and releases the kernel's internal reference to the child's `pid` struct.  This is the
correct cleanup sequence: `waitpid` first (removes zombie), then close pidfd (releases pid
struct).

**Crate usage:**

- `libc::clone_args` — the `#[repr(C)]` struct passed to `clone3(2)`.  Relevant fields:
  - `flags`: `CLONE_PIDFD` instructs the kernel to allocate a pidfd for the child;
  - `pidfd`: pointer to a `c_int` that the kernel writes the new fd number into;
  - `exit_signal`: set to `SIGCHLD` so the parent receives `SIGCHLD` on child exit, matching
    `fork(2)` semantics and making the child wait-able with `waitpid(2)`;
  - `stack = 0`: the child inherits a copy-on-write copy of the parent's address space,
    exactly as `fork(2)` does.

- `libc::syscall(libc::SYS_clone3, args_ptr, size_of::<clone_args>())` — the syscall
  interface.  Returns the child PID in the parent, 0 in the child, negative on error.

- `libc::waitpid(child_pid, &mut status, 0)` — reaps the zombie child.  `nix` and `rustix`
  both provide typed `waitpid` wrappers, but this binary uses `libc` directly because it
  already depends on `libc` for `clone3`/`_exit`.

- `libc::_exit(0)` in the child — bypasses `atexit(3)` handlers and `stdio` buffer
  flushing.  After a fork-like operation both parent and child share the same `stdio`
  buffers; calling `exit(3)` (which flushes) in the child would double-flush any buffered
  output.  `_exit(2)` terminates the child immediately without touching shared state.

- `std::os::fd::OwnedFd::from_raw_fd(pidfd_raw)` — wraps the raw fd number written by the
  kernel into a safe `OwnedFd` that closes the fd on drop.

**Usage:**

```
clone3_pidfd
```

---

## Design notes

### Why `rustix` for `pidfd_open` / `pidfd_send_signal` / `pidfd_getfd`

`rustix` provides typed, safe wrappers for these three syscalls as of its current release.
All three are covered because they became part of the stable Linux UAPI early enough (5.1,
5.3, 5.6) to be well-established by the time `rustix` added them.  Using `rustix` here
gives type safety (`Pid`, `Signal`, `ForeignRawFd`, `PidfdFlags` are all distinct types),
`OwnedFd` return values that close on drop, and `errno` propagation as `rustix::io::Errno`.

### Why `libc::syscall` for `process_madvise` and `clone3`

`process_madvise(2)` (Linux 5.10) and `clone3(2)` (Linux 5.3) are absent from `rustix`
and `nix` 0.29.  The general rule in this workspace is:

1. `rustix` — preferred for anything it wraps.
2. `nix` — for what `rustix` lacks (POSIX mqueues, named semaphores, fanotify, etc.).
3. `libc` — escape hatch only for syscalls neither crate wraps.

Both `process_madvise` and `clone3` fall squarely into category 3.

### `CLONE_PIDFD` vs `fork` + `pidfd_open`

| Approach | Race-free? | Notes |
|---|---|---|
| `fork` + `pidfd_open` | No | Child may exit and PID be reused before `pidfd_open` |
| `clone3` + `CLONE_PIDFD` | Yes | Kernel fills pidfd atomically before returning to parent |

The `clone3` + `CLONE_PIDFD` approach is always preferred in production code such as
container runtimes (`systemd`, `containerd`, `runc`).

### `OwnedFd` and resource safety

Every pidfd returned by `rustix` wrappers is an `OwnedFd`: it closes the underlying kernel
file descriptor when dropped.  The `clone3_pidfd` binary constructs an `OwnedFd` from the
raw fd number written by the kernel using `OwnedFd::from_raw_fd`, which is the correct
pattern for adopting kernel-allocated fds into Rust's ownership model.
