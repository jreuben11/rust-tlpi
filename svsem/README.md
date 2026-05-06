# svsem — System V Semaphores (TLPI §47)

System V semaphores are the oldest UNIX IPC semaphore mechanism. They differ fundamentally
from POSIX semaphores in that the kernel manages *sets* of semaphores as a single object
(not individual semaphores), and all operations on a set are performed atomically via a
single `semop(2)` call that can simultaneously adjust multiple semaphores in the set.

Key concepts:
- `semget(2)` creates a semaphore *set* identified by an integer key (or `IPC_PRIVATE` for
  anonymous sets). A set contains one or more semaphores; the count is fixed at creation.
- `semop(2)` applies an array of `sembuf` operations to a set atomically — either all
  succeed or all block (or fail with `EAGAIN`/`EINTR`). This all-or-nothing guarantee
  prevents deadlocks in lock-ordering protocols.
- `semctl(2)` provides control and query operations: `IPC_STAT`, `IPC_RMID`, `SETVAL`,
  `GETVAL`, `SETALL`, `GETALL`, `GETNCNT`, `GETZCNT`, `SEM_INFO`, and more.
- `SEM_UNDO` in `sembuf.sem_flg` causes the kernel to maintain a per-process adjustment
  list. On process exit (normal or abnormal), the kernel reverses all `SEM_UNDO`
  adjustments, preventing resource leaks when a lock-holder dies.
- There is no `libc` alternative to `libc` for SysV IPC: `nix` 0.29–0.31 deliberately
  excludes the SysV IPC suite (`msgget`/`semget`/`shmget` etc.), so all binaries in this
  crate call `libc` directly.

TLPI reference: Chapter 47 (§47).
Book homepage: https://man7.org/tlpi/
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `svsem_create` — [`src/bin/svsem_create.rs`](src/bin/svsem_create.rs)

**TLPI §47.1** | C source: [`svsem_create.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_create.c.html)

Creates a new SysV semaphore set or opens an existing one, then prints the integer semaphore
ID to stdout.

**Usage:** `svsem_create [-cx] {-k <key> | -p} <nsems> [octal-perms]`

Flags:
- `-c` — pass `IPC_CREAT` to `semget` (create if absent)
- `-x` — pass `IPC_CREAT | IPC_EXCL` (fail if already exists)
- `-p` — use `IPC_PRIVATE` as the key (anonymous set, only accessible via the returned ID)
- `-k <key>` — use a specific integer key (shared with other processes that know the key)

**`libc` API:**
- `libc::semget(key, nsems, flags) -> c_int` — the kernel creates a new semaphore set in
  the IPC namespace (or returns the ID of an existing one matching `key`). All semaphores in
  a new set are initialized to 0 by the kernel; the application must initialize them before
  use. Returns `-1` on error; the returned ID is the handle for all subsequent operations.
  `IPC_CREAT` and `IPC_EXCL` behave identically to `O_CREAT`/`O_EXCL` for `open(2)`.
- `libc::semctl(id, 0, IPC_RMID)` — used in tests to clean up. Destroys the set; any
  blocked `semop(2)` callers receive `EINVAL`.

**Rust notes:** `semget_create` is extracted as a standalone function to permit unit testing
without CLI argument parsing. Tests cover the happy path (IPC_PRIVATE succeeds) and the
error path (`nsems=0` returns `EINVAL` on Linux).

---

### `svsem_op` — [`src/bin/svsem_op.rs`](src/bin/svsem_op.rs)

**TLPI §47.2** | C source: [`svsem_op.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_op.c.html)

Applies one or more semaphore operations to an existing set. Operations are specified on the
command line and passed as a single atomic `semop(2)` call.

**Usage:** `svsem_op <semid> <semnum>{+|-}<value>[u] ...`

Examples:
- `svsem_op 3 0-1u` — decrement semaphore 0 by 1 with `SEM_UNDO`
- `svsem_op 3 0-1u 1+2` — atomically decrement sem 0 and increment sem 1

**`libc` API:**
- `libc::sembuf` — the operation descriptor struct with three fields:
  - `sem_num: c_ushort` — zero-based index of the semaphore within the set
  - `sem_op: c_short` — adjustment: positive increments (release), negative decrements
    (acquire, blocks if value < |sem_op|), zero waits until value equals 0
  - `sem_flg: c_short` — bitfield; `SEM_UNDO` (0x1000) or `IPC_NOWAIT` (0x800)
- `libc::semop(semid, ops_ptr, nsops) -> c_int` — the core atomic operation. The kernel
  applies all `nsops` operations simultaneously. If any operation would block and
  `IPC_NOWAIT` is set in that operation's flags, the entire call returns `EAGAIN`
  immediately. Without `IPC_NOWAIT`, the call blocks until all operations can proceed.
  The atomicity guarantee is the key property that prevents deadlocks when acquiring
  multiple resources: either all locks are acquired or none are.

**Rust notes:** `parse_op` parses the `N[+|-]V[u]` format using `char_indices` to locate the
sign character. `SEM_UNDO` is `0x1000 = 4096`, which fits in `i16` (max 32767); the
`#[allow(clippy::cast_possible_truncation)]` annotation documents this safe cast.

---

### `svsem_setall` — [`src/bin/svsem_setall.rs`](src/bin/svsem_setall.rs)

**TLPI §47.3** | C source: [`svsem_setall.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_setall.c.html)

Bulk-initializes all semaphores in an existing set to specified values using `semctl(SETALL)`.

**Usage:** `svsem_setall <semid> <val>...`

Example: `svsem_setall 3 1 0 2` sets semaphores 0, 1, 2 to values 1, 0, and 2 respectively.

**`libc` API:**
- `libc::semctl(semid, 0, SETALL=17, ptr)` — writes all semaphore values atomically from
  a `c_ushort` array. The array length must match `sem_nsems` (the count in the set); the
  kernel does not validate the length, so passing too-short a slice is undefined behaviour.
  The fourth argument is passed as a raw pointer (`vals.as_ptr()`) since `semctl(2)` takes
  a `union semun` whose `array` member is `unsigned short *`.
- `libc::semctl(semid, 0, GETALL=13, ptr)` — the inverse: reads all values into a
  `c_ushort` buffer. Used only in tests to verify the `SETALL` round-trip.

**Rust notes:** `SETALL=17` and `GETALL=13` are raw integer constants because `libc` does
not export them as named constants on Linux. The `getall` function is gated with `#[cfg(test)]`
since it exists only to support the round-trip test.

---

### `svsem_mon` — [`src/bin/svsem_mon.rs`](src/bin/svsem_mon.rs)

**TLPI §47.4** | C source: [`svsem_mon.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_mon.c.html)

Displays detailed status of a semaphore set: metadata, timestamps, per-semaphore values,
and wait-queue counts.

**Usage:** `svsem_mon <semid>`

**`libc` API:**
- `libc::semctl(semid, 0, IPC_STAT, &mut ds)` — fills a `libc::semid_ds` struct with
  set-level metadata: `sem_nsems` (count), `sem_otime` (time of last `semop`), `sem_ctime`
  (time of last `semctl` change), and the permission struct `sem_perm`. The `&raw mut ds`
  syntax (Rust 2024 raw reference) is used to pass the pointer safely without creating an
  intermediate reference.
- `libc::semctl(semid, semnum, GETVAL=12)` — returns the current integer value of
  semaphore `semnum`. The return value is the semaphore value on success, `-1` on error.
  No fourth argument is needed for single-value queries.
- `libc::semctl(semid, semnum, GETNCNT=14)` — returns the count of processes currently
  blocked in `semop` waiting for the semaphore value to become greater than zero (i.e.,
  waiting to decrement it).
- `libc::semctl(semid, semnum, GETZCNT=15)` — returns the count of processes blocked
  waiting for the semaphore value to reach exactly zero.

**Rust notes:** `GETVAL`, `GETNCNT`, and `GETZCNT` are defined as module-level constants
since `libc` does not export them by name on Linux. `sem_nsems` is a `c_ulong`; it is
narrowed to `c_int` with `try_from`, clamping to `c_int::MAX` on overflow to avoid a
panic in the loop bound.

---

### `svsem_info` — [`src/bin/svsem_info.rs`](src/bin/svsem_info.rs)

**TLPI §47.5** | C source: [`svsem_info.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_info.c.html)

Displays system-wide SysV semaphore resource limits and current usage counts.

**Usage:** `svsem_info`

**`libc` API:**
- `libc::semctl(0, 0, SEM_INFO=19, &mut info)` — a Linux-specific `semctl` command that
  fills a `libc::seminfo` struct with both kernel compile-time limits and live usage
  counters. Fields reported:
  - `semmni` — maximum number of semaphore sets system-wide
  - `semmns` — maximum total semaphores across all sets
  - `semmsl` — maximum semaphores per set
  - `semopm` — maximum operations per `semop(2)` call
  - `semvmx` — maximum semaphore value (typically 32767)
  The return value of `semctl(SEM_INFO)` is the highest currently-allocated semaphore set
  index. Iterating `0..=max_idx` with `SEM_STAT` would enumerate all live sets.

**Rust notes:** `SEM_INFO=19` is a Linux-specific command not exported by `libc`, so it is
defined as a local constant. The cast `(&raw mut info).cast::<libc::seminfo>()` is needed
because `semctl`'s variadic fourth argument is typed as `*mut seminfo` for this command.

---

### `svsem_rm` — [`src/bin/svsem_rm.rs`](src/bin/svsem_rm.rs)

**TLPI §47.6** | C source: [`svsem_rm.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_rm.c.html)

Removes one or more SysV semaphore sets by their integer IDs.

**Usage:** `svsem_rm <semid>...`

Tagged `[A]` — the destructive test requires `TLPI_ALLOW_DESTRUCTIVE=1`.

**`libc` API:**
- `libc::semctl(semid, 0, IPC_RMID)` — destroys the semaphore set immediately. Any
  processes currently blocked in `semop(2)` on the set are woken with `EINVAL` (not
  `EINTR`). The ID is released and may be reused for future `semget` calls. The `semnum`
  argument (0) is ignored for `IPC_RMID` but must be supplied.

**Rust notes:** Multiple semaphore IDs are accepted as separate command-line arguments.
The `#[ignore]` on the destructive test is documented with the reason and the guard
variable (`TLPI_ALLOW_DESTRUCTIVE=1`), consistent with the CLAUDE.md destructive-test
convention. A separate non-destructive test verifies that `semctl(IPC_RMID)` on an invalid
ID returns an error.

---

### `svsem_demo` — [`src/bin/svsem_demo.rs`](src/bin/svsem_demo.rs)

**TLPI §47.7** | C source: [`svsem_demo.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_demo.c.html)

Demonstrates mutual exclusion using a binary SysV semaphore. Forks `nchildren` child
processes; each acquires the semaphore, prints its PID, sleeps briefly, then releases it.
Because the semaphore enforces mutual exclusion, only one child is in the critical section
at a time.

**Usage:** `svsem_demo <nchildren> <nloops>`

**`libc` API:**
- `libc::semget(IPC_PRIVATE, 1, IPC_CREAT | 0o600)` — creates an anonymous single-semaphore
  set visible only to the creating process and its `fork(2)` descendants (they inherit the
  open semaphore ID).
- `libc::semctl(semid, 0, SETVAL=16, 1)` — initializes the binary semaphore to 1 (released).
  The fourth argument is passed as `1 as c_int`; on Linux `semctl`'s variadic fourth
  argument is an `int` for `SETVAL`.
- `libc::semop(semid, &raw mut sop, 1)` — called with `sem_op=-1` to acquire (decrement
  from 1 to 0; blocks if already 0) and `sem_op=+1` to release (increment from 0 to 1).
- `libc::fork()` — creates child processes that inherit the semaphore ID.
- `libc::waitpid(-1, null_mut(), 0)` — reaps all children in the parent.
- `libc::_exit(0)` — child exits without flushing stdio buffers; necessary after `fork` to
  prevent double-flush of the parent's buffered output.
- `libc::semctl(semid, 0, IPC_RMID)` — cleans up the set after all children have exited.

**Rust notes:** `semop1` is a thin helper that constructs a single-element `sembuf` and
calls `semop(2)`. The Rust `std::thread::sleep` is used instead of `libc::usleep` for the
in-critical-section delay. The `SETVAL` command (16) is defined as a local constant.

---

### `svsem_good_init` — [`src/bin/svsem_good_init.rs`](src/bin/svsem_good_init.rs)

**TLPI §47.8** | C source: [`svsem_good_init.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_good_init.c.html)

Demonstrates the race-free initialization pattern for a named (keyed) SysV semaphore set.

**Usage:** `svsem_good_init <key>`

**The race problem:** `semget(IPC_CREAT)` and `semctl(SETVAL)` are two separate syscalls.
Between them, another process that also calls `semget(IPC_CREAT, key, ...)` obtains the
same (uninitialized, value=0) set and may begin using or initializing it before the first
process's `SETVAL` completes.

**The safe pattern (three phases):**
1. Attempt exclusive creation: `semget(key, 1, IPC_CREAT | IPC_EXCL | 0o600)`.
   - If successful, this process is the sole initializer.
   - If `EEXIST`, the set already exists; go to phase 2.
2. Non-creating processes: open the existing set and poll `sem_otime` via `IPC_STAT`
   until it becomes non-zero.
3. The creating process calls `semctl(SETVAL)` then a `semop(sem_op=0)` no-op to update
   `sem_otime` — this is the signal that initialization is complete.

**`libc` API:**
- `libc::semget(key, 1, IPC_CREAT | IPC_EXCL | 0o600)` — exclusive creation; `EEXIST` on
  collision.
- `libc::semget(key, 1, 0o600)` — open existing set (no `IPC_CREAT`); used by losing
  processes after observing `EEXIST`.
- `libc::semctl(semid, 0, IPC_STAT, &raw mut ds)` — polled by waiters; `ds.sem_otime` is
  set by the kernel to the time of the last `semop(2)` on the set. A zero value means no
  `semop` has been performed yet, i.e., initialization is not complete.
- `libc::semop(semid, &raw mut sop, 1)` with `sem_op=0` — a wait-for-zero operation on a
  semaphore that is already 0 succeeds immediately but causes the kernel to update
  `sem_otime`. This is the signal to waiting processes that initialization is complete.
- `libc::semctl(semid, 0, SETVAL=16, initial_val)` — sets the semaphore to its operational
  initial value.

**Rust notes:** The `EEXIST` check uses `std::io::Error::last_os_error().raw_os_error()` to
compare against `libc::EEXIST`. The poll loop in `wait_for_init` sleeps 1 ms per iteration
using `std::thread::sleep` rather than a busy-spin.

---

### `svsem_bad_init` — [`src/bin/svsem_bad_init.rs`](src/bin/svsem_bad_init.rs)

**TLPI §47.8** | C source: [`svsem_bad_init.c`](https://man7.org/tlpi/code/online/dist/svsem/svsem_bad_init.c.html)

Demonstrates the *incorrect* (racy) initialization pattern as a pedagogical contrast to
`svsem_good_init`.

**Usage:** `svsem_bad_init <key>`

**The race:** Using `IPC_CREAT` without `IPC_EXCL` allows multiple concurrent processes to
all call `semget(key, 1, IPC_CREAT | 0o600)` and all receive the same semaphore ID. Each
then proceeds to call `semctl(SETVAL, 1)`. Between the `semget` and `SETVAL` calls, another
process may observe the uninitialized (zero) value and incorrectly treat the semaphore as
unavailable or already released. Two concurrent `SETVAL` calls may also race, leaving the
semaphore in an indeterminate state.

**`libc` API:**
- `libc::semget(key, 1, IPC_CREAT | 0o600)` — the problematic pattern: no `IPC_EXCL` means
  any number of processes can "create" the same set simultaneously.
- `libc::semctl(semid, 0, SETVAL=16, 1 as c_int)` — called immediately after, creating the
  race window.

**Rust notes:** This binary exists for pedagogical comparison only. Its unit test is a
no-op smoke test (`test_bad_init_compiles`) that just verifies the code compiles; the racy
behaviour cannot be deterministically reproduced in a unit test. Real testing of the race
requires two concurrent processes and precise scheduling, which is impractical in automated
tests.

---

### `binary_sems` — [`src/bin/binary_sems.rs`](src/bin/binary_sems.rs)

**TLPI §47.8** | C source: [`binary_sems.c`](https://man7.org/tlpi/code/online/dist/svsem/binary_sems.c.html)

Implements a reusable binary semaphore abstraction over a SysV semaphore set, with
`SEM_UNDO` for automatic cleanup on process death.

**Usage:** `binary_sems`

The binary demonstrates the abstraction by: creating a 1-semaphore set, reserving it in
the parent, forking a child that blocks attempting to reserve the same semaphore, then
releasing from the parent to unblock the child.

**`libc` API:**
- `libc::semget(IPC_PRIVATE, nsems, IPC_CREAT | 0o600)` — creates an anonymous set.
- `libc::semctl(semid, i, SETVAL=16, 1 as c_int)` — initializes each semaphore to 1
  (released state) in a loop.
- `libc::semop(semid, &raw mut sop, 1)` with `SEM_UNDO` in `sem_flg`:
  - `sem_op=-1` (reserve/acquire): blocks if value is 0; decrements to 0 when it succeeds.
  - `sem_op=+1` (release): increments value back to 1, unblocking any waiter.
  The `SEM_UNDO` flag causes the kernel to record the adjustment. If the process exits
  without explicitly releasing, the kernel reverses the adjustment (increments back to 1),
  preventing resource leaks.
- `libc::fork()`, `libc::waitpid(-1, null_mut(), 0)`, `libc::_exit(0)` — process management.
- `libc::semctl(semid, 0, IPC_RMID)` — cleanup.

**Rust notes:** `SEM_UNDO_FLAG` is computed as `libc::SEM_UNDO as c_short` with an explicit
`#[allow(clippy::cast_possible_truncation)]` annotation documenting that `SEM_UNDO=0x1000`
fits safely in `i16`. The abstraction functions `bs_reserve`, `bs_release`, and `bs_create`
are standalone free functions (matching the C source structure) rather than methods on a
struct; this keeps the code close to the TLPI example while remaining idiomatic Rust.

---

### `event_flags` — [`src/bin/event_flags.rs`](src/bin/event_flags.rs)

**TLPI §47.9** | C source: [`event_flags.c`](https://man7.org/tlpi/code/online/dist/svsem/event_flags.c.html)

Implements an event-flag abstraction over a SysV semaphore: a one-shot or level-triggered
signalling mechanism where a producer raises the flag and a consumer waits for it.

**Usage:** `event_flags`

An event flag differs from a binary semaphore: the initial value is 0 (not signalled), the
producer increments to 1 to signal, and the consumer decrements by 1 to consume the event.
Unlike a mutex, the consumer cannot "own" the flag; it is purely a notification channel.

The binary forks a consumer that blocks waiting for the event, waits 300 ms in the parent,
then signals the event to unblock the consumer.

**`libc` API:**
- `libc::semget(IPC_PRIVATE, 1, IPC_CREAT | 0o600)` — anonymous single-semaphore set.
- `libc::semctl(semid, 0, SETVAL=16, 0 as c_int)` — initializes the flag to 0
  (not-yet-signalled state). This distinguishes it from a binary semaphore which starts at 1.
- `libc::semop` for `ef_wait`: `sem_op=-1` — blocks until value ≥ 1, then decrements to 0.
  This is the "consume event" operation; the consumer blocks if the producer hasn't signalled.
- `libc::semop` for `ef_signal`: `sem_op=+1` — increments value from 0 to 1, unblocking
  any waiting consumer.
- `libc::fork()`, `libc::waitpid(-1, null_mut(), 0)`, `libc::_exit(0)` — process management.
- `libc::semctl(semid, 0, IPC_RMID)` — cleanup.

**Rust notes:** The source file contains an inline discussion (as doc comments) of two
competing designs for the "wait for event" semantic:
1. `sem_op=0` (wait-for-zero): blocks until value is 0; useful only when the signal is a
   decrement. Incorrect here because the initial value is already 0.
2. `sem_op=-1` (wait-for-non-zero, then consume): the pattern used — blocks until value ≥ 1
   then decrements. This is the standard counting-semaphore event pattern.

The test `test_signal_then_wait` exercises the signal-before-wait case (pre-signalled flag)
to verify that `ef_wait` does not block when the semaphore is already > 0.

---

## `sembuf` struct layout

The `libc::sembuf` struct mirrors the POSIX/Linux ABI exactly:

```rust
// libc definition (do not redefine)
pub struct sembuf {
    pub sem_num: c_ushort,  // semaphore index in the set
    pub sem_op:  c_short,   // operation: positive=increment, negative=decrement, 0=wait-for-zero
    pub sem_flg: c_short,   // SEM_UNDO (0x1000) | IPC_NOWAIT (0x800)
}
```

The kernel processes an array of `sembuf` entries atomically. In Rust, a `&mut [sembuf]`
slice is passed to `semop(2)` as a raw pointer with its length:

```rust
libc::semop(semid, ops.as_mut_ptr(), ops.len())
```

`semop(2)` takes a mutable pointer because the kernel may need to write back to the array
in some implementations (though in practice it reads only).

---

## `semun` union (for reference)

POSIX defines a `semun` union for `semctl`'s fourth argument:

```c
union semun {
    int              val;    /* SETVAL */
    struct semid_ds *buf;    /* IPC_STAT, IPC_SET */
    unsigned short  *array;  /* SETALL, GETALL */
    struct seminfo  *__buf;  /* SEM_INFO (Linux) */
};
```

In Rust, `libc` does not expose `semun` as a typed union. Instead, each `semctl` call
passes the appropriate type directly as the variadic fourth argument:
- `SETVAL`: `1 as libc::c_int`
- `IPC_STAT`: `&raw mut ds` (pointer to `semid_ds`)
- `SETALL`/`GETALL`: `vals.as_ptr()` / `vals.as_mut_ptr()` (pointer to `c_ushort` array)
- `SEM_INFO`: `(&raw mut info).cast::<libc::seminfo>()`

This is safe because `semctl(2)` is a variadic C function; the kernel dispatches on the
`cmd` argument to determine which union member to access.

---

## SEM_UNDO and crash safety

When a process acquires a semaphore with `SEM_UNDO` and then terminates (by any means
including `SIGKILL`), the kernel's adjustment list for that process is applied in reverse:
each `SEM_UNDO` decrement is converted to an increment, restoring the semaphore to the
state it would be in had the process never acquired it. This prevents semaphore leaks when
lock-holders crash.

`SEM_UNDO` is used in `binary_sems` but deliberately *not* in `svsem_demo`, which owns the
semaphore for its entire lifetime and cleans up on normal exit. Using `SEM_UNDO` everywhere
is the safe default for any semaphore that represents a resource with a finite holder
lifetime.

---

## Atomic multi-semaphore operations and deadlock prevention

The classic deadlock scenario: process A acquires lock 1 then waits for lock 2; process B
acquires lock 2 then waits for lock 1. With `semop(2)`, this can be avoided entirely: a
process can atomically request *both* locks in a single `semop` call. The kernel blocks the
call until both semaphores can be decremented simultaneously, then applies both decrements
at once — no intermediate state where one lock is held and the other is not.

Example in `svsem_op`:
```
svsem_op <id> 0-1 1-1   # atomically acquire semaphores 0 and 1
```

This is unique to SysV semaphores; POSIX semaphores offer no equivalent.

---

## Testing

Unit tests live in `#[cfg(test)]` modules at the bottom of each binary source file. They
use `libc::semget(IPC_PRIVATE, ...)` to create anonymous sets that are private to the test
process and automatically cleaned up with `libc::semctl(IPC_RMID)`.

Integration tests are in `tests/integration.rs`. All integration tests are `#[ignore]` and
require `TLPI_ALLOW_DESTRUCTIVE=1` because they spawn child processes that create and
remove real SysV IPC objects:

```bash
# Run integration tests in a container with SysV IPC namespace:
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p svsem --include-ignored
```
