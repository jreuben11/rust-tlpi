# filelock — File Locking (TLPI §55)

Linux provides two distinct advisory file-locking mechanisms. `flock(2)` offers
whole-file locking tied to an *open file description* — it is simple, inherited
across `fork(2)`, and survives `dup(2)`, but is unsupported on NFS and cannot lock
byte ranges. `fcntl(2)` POSIX record locks (`F_SETLK`/`F_SETLKW`/`F_GETLK`) lock
arbitrary byte ranges per-process; they are automatically released when **any** file
descriptor in the same process is closed, and are not inherited by child processes
after `exec(2)`. Linux 3.15+ also provides Open File Description (OFD) locks
(`F_OFD_SETLK`) that combine byte-range precision with the inheritance semantics of
`flock` — those are noted in the TLPI text but not yet in this crate.

Both mechanisms are purely advisory unless the filesystem is mounted with mandatory
locking enabled (a rarely used and deprecated feature in modern kernels). Deadlock
detection is performed by the kernel for `F_SETLKW`: if acquiring a lock would create
a cycle in the wait graph across processes, `fcntl` returns `EDEADLK` immediately.
Lock coalescing means that adjacent or overlapping `fcntl` lock regions held by the
same process are merged into a single region by the kernel.

TLPI reference: Chapter 55 (§55).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `t_flock` — [`src/bin/t_flock.rs`](src/bin/t_flock.rs)

**TLPI §55.2** | C source: [`filelock/t_flock.c`](https://man7.org/tlpi/code/online/dist/filelock/filelock/t_flock.c.html)

Demonstrates `flock(2)` whole-file advisory locking. The binary opens (or creates) a
file, acquires the requested lock type — shared (`LOCK_SH`), exclusive (`LOCK_EX`), or
unlock (`LOCK_UN`) — then pauses until the user presses Enter, at which point the lock
is released by dropping the RAII guard.

The key semantical point is that `flock` locks are attached to the *open file
description*, not to the file descriptor number or the process. This means:

- A `fork(2)` causes parent and child to share the same open file description and
  therefore share the lock — neither can independently upgrade or release it without
  affecting the other.
- `dup(2)` / `dup2(2)` create additional fds referencing the same description; the
  lock persists until all such fds are closed.
- A second `open(2)` call on the same path creates a *new* open file description with
  its own independent lock state, even within the same process.
- `flock` cannot lock sub-file regions; the entire file is either locked or not.
- Upgrading from shared to exclusive blocks atomically: the kernel releases the shared
  lock and re-acquires exclusive in one operation, but blocks if any other process holds
  a conflicting lock.

```
Usage: t_flock file {s|x|u} [nb]
```

**Crate usage:**

- `nix::fcntl::Flock` — safe RAII wrapper around the raw `flock(2)` syscall. The
  `Flock::lock(file, arg)` call passes `LOCK_SH`/`LOCK_EX`/`LOCK_UN` (optionally ORed
  with `LOCK_NB` for the nonblocking variants) to the kernel. Dropping the `Flock`
  guard calls `flock(fd, LOCK_UN)` automatically, preventing lock leaks even on error
  paths.
- `nix::fcntl::FlockArg` — enum encoding the four `flock(2)` operation flags:
  `LockShared`, `LockSharedNonblock`, `LockExclusive`, `LockExclusiveNonblock`, and
  `Unlock`.
- `std::fs::OpenOptions` — used to open or create the file; `nix::fcntl::Flock` accepts
  any `AsFd`-implementing type, including `std::fs::File`.

---

### `i_fcntl_locking` — [`src/bin/i_fcntl_locking.rs`](src/bin/i_fcntl_locking.rs)

**TLPI §55.3** | C source: [`filelock/i_fcntl_locking.c`](https://man7.org/tlpi/code/online/dist/filelock/filelock/i_fcntl_locking.c.html)

Demonstrates POSIX record (byte-range) locking with `fcntl(F_SETLK)` and
`fcntl(F_SETLKW)`. The binary locks an arbitrary byte range of a file with a read or
write lock, prints confirmation, then waits for Enter before releasing.

POSIX record locks differ from `flock` in several important ways:

- **Granularity**: the `struct flock` `l_start`/`l_len` fields identify the byte range
  to lock. Setting `l_len = 0` means "from `l_start` to the current (or future) EOF",
  regardless of the actual file size at the time of the call.
- **Sharing rules**: multiple processes may simultaneously hold `F_RDLCK` locks on
  overlapping ranges. A single `F_WRLCK` excludes all other locks (read or write) on
  any overlapping byte.
- **Per-process, not per-fd**: if a process opens the same file twice and holds an
  `F_RDLCK` on fd 3, closing fd 4 (the second open) silently releases the lock on fd 3
  too, because POSIX locks are keyed by `(pid, inode)`, not by fd. This is the classic
  POSIX lock pitfall.
- **No inheritance across `exec`**: POSIX locks are released when the process calls
  `execve(2)` unless `O_CLOEXEC` semantics preserve fd lifetime — but the locks
  themselves are still dropped on exec.
- **Kernel deadlock detection**: `F_SETLKW` sleeps until the lock is available, but
  if acquisition would create a wait cycle the kernel immediately returns `EDEADLK`.
- **Lock coalescing/splitting**: adjacent regions locked by the same process with the
  same type are automatically merged. Unlocking a sub-range of a larger lock splits it
  into two.

```
Usage: i_fcntl_locking file {r|w|u} start length [wait]
```

**Crate usage:**

- `rustix::fs::open` — opens (or creates) the file using `O_RDWR | O_CREAT`. `rustix`
  wraps the `openat(2)` syscall with typed `OFlags` and `Mode` arguments; unlike `libc`
  it returns an `OwnedFd` directly.
- `nix::fcntl::fcntl` with `FcntlArg::F_SETLK(&flock)` or `FcntlArg::F_SETLKW(&flock)`
  — issues the `fcntl(2)` syscall. `nix` provides typed enum variants for the cmd
  argument, preventing accidental use of the wrong integer constant. `F_SETLK` returns
  `EAGAIN` immediately on contention; `F_SETLKW` blocks until the lock is granted or
  `EDEADLK`/`EINTR` occurs.
- `libc::flock` struct — the `struct flock` layout used by `fcntl(2)`. Neither `rustix`
  nor `nix` exposes its own lock-descriptor struct for `F_SETLK`; `nix::FcntlArg`
  wraps `*const libc::flock` directly, so `libc` is used for the struct definition.
  `libc::F_RDLCK`, `libc::F_WRLCK`, `libc::F_UNLCK` provide the `l_type` constants.

---

### `region_locking` — [`src/bin/region_locking.rs`](src/bin/region_locking.rs)

**TLPI §55.3** | C source: [`filelock/region_locking.c`](https://man7.org/tlpi/code/online/dist/filelock/filelock/region_locking.c.html)

Demonstrates `fcntl(F_GETLK)` — the lock-query facility. Rather than acquiring a lock,
the binary asks the kernel: "would the lock I describe here conflict with any existing
lock?" The kernel either sets `l_type` to `F_UNLCK` (no conflict) or fills in the
`struct flock` with the details of the first blocking lock it finds.

`F_GETLK` is useful for diagnostic and monitoring purposes:

- The returned `l_pid` identifies the process holding the conflicting lock, which can be
  correlated with `/proc/<pid>/fd` to find the exact file descriptor.
- The returned `l_start` and `l_len` describe the extent of the blocking lock, which
  may be larger than the queried range due to lock coalescing.
- `F_GETLK` is strictly advisory: the lock state may change between the query and any
  subsequent `F_SETLK` call. It can never substitute for proper locking; it is a
  snapshot at a moment in time.
- `F_GETLK` always succeeds (returns 0); the result is encoded in the modified
  `struct flock`, not the return value.

```
Usage: region_locking file {r|w} start length
```

**Crate usage:**

- `rustix::fs::open` — opens (or creates) the file as in `i_fcntl_locking`, returning
  an `OwnedFd`.
- `nix::fcntl::fcntl` with `FcntlArg::F_GETLK(&mut flock)` — the `mut` reference is
  essential: the kernel writes back into the `struct flock` passed by the caller.
  `nix` exposes `F_GETLK` as a distinct `FcntlArg` variant, making it a compile-time
  error to pass a non-mutable reference.
- `libc::flock` struct — same role as in `i_fcntl_locking`. The `l_type` field on
  return is compared against `libc::F_UNLCK`, `libc::F_RDLCK`, and `libc::F_WRLCK`
  to interpret the kernel's answer.

---

### `create_pid_file` — [`src/bin/create_pid_file.rs`](src/bin/create_pid_file.rs)

**TLPI §55.6** | C source: [`filelock/create_pid_file.c`](https://man7.org/tlpi/code/online/dist/filelock/filelock/create_pid_file.c.html)

Demonstrates the standard daemon singleton pattern: use `fcntl F_SETLK` on a PID file
to guarantee at most one instance is running, even if the previous instance died without
cleaning up.

The sequence is:

1. Open/create the PID file with `O_RDWR | O_CREAT` and permissions `0644`.
2. Attempt a whole-file write lock (`F_WRLCK`, `l_start=0`, `l_len=0`) using `F_SETLK`
   (non-blocking). If the lock fails with `EACCES`/`EAGAIN`, another instance is alive.
3. Truncate the file to zero with `ftruncate(2)` to clear any stale PID.
4. Write the current PID followed by a newline.
5. Keep the fd open for the lifetime of the process; the lock is automatically released
   when the process exits (or the fd is closed).

The critical advantage over `O_EXCL` file creation is stale-PID immunity: if the
previous daemon died without deleting the PID file, `O_EXCL` would falsely detect a
running instance. With `F_SETLK`, the lock evaporates with the dead process, so the new
instance succeeds immediately. The truncate-then-write sequence is also important: it
prevents a longer PID written previously (e.g., "99999") from leaving trailing digits
after a shorter current PID (e.g., "123") is written.

```
Usage: create_pid_file pidfile
```

**Crate usage:**

- `rustix::fs::open` — opens/creates the PID file. `rustix` returns an `OwnedFd`
  directly, avoiding the `libc` integer-fd style and making ownership clear.
- `nix::fcntl::fcntl` with `FcntlArg::F_SETLK(&flock)` — the non-blocking exclusive
  lock attempt. If another process already holds any lock on the file, `fcntl` returns
  `EACCES` or `EAGAIN` immediately rather than blocking.
- `libc::flock` struct — `l_type: F_WRLCK`, `l_whence: SEEK_SET`, `l_start: 0`,
  `l_len: 0` encodes a whole-file write lock. `l_len = 0` means "extend to EOF" even
  if the file grows after the lock is acquired.
- `rustix::fs::ftruncate` — truncates the open PID file to zero bytes before writing
  the new PID. Using the fd (rather than a path-based `truncate(2)`) avoids a TOCTOU
  race where a symlink could be swapped between open and truncate.
- `rustix::io::write` — writes the current PID string to the fd. Both `ftruncate` and
  `write` here operate on the same `OwnedFd` that holds the lock, so they are
  guaranteed to affect the file that was locked rather than a replacement.

---

## Testing

Unit tests live at the bottom of each `src/bin/*.rs` file (inside `#[cfg(test)]`
modules) and use `tempfile::tempdir()` to create isolated temporary directories.
Integration tests in `tests/integration.rs` exercise the binary executables as
subprocesses via `std::process::Command`, including a cross-process lock-contention
test that verifies `i_fcntl_locking` returns a failure exit code when a write lock is
already held by another process (`F_SETLK` → `EAGAIN`).

Key test scenarios:
- Shared and exclusive `flock` acquisition succeeds on an uncontested file.
- RAII drop releases the lock: a second acquisition on the same path succeeds after the
  first guard is dropped.
- POSIX write lock on a specific byte range (`start=10`, `length=10`).
- `F_UNLCK` on an unlocked file is a no-op (always succeeds per POSIX).
- `region_locking` reports "No conflicting lock" when no other process holds the range.
- `create_pid_file` truncates stale content and writes only the current PID.
- Cross-process contention: a second `i_fcntl_locking` process trying `F_SETLK` on an
  already-locked range exits non-zero.
