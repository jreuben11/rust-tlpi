# psem — POSIX Named Semaphores (TLPI §53)

POSIX named semaphores provide inter-process synchronisation via counting semaphores
identified by slash-prefixed names (e.g. `/mysem`).  The kernel creates a backing file
under `/dev/shm/sem.<name>` that persists until `sem_unlink(3)` is called, analogous to
`unlink(2)` for regular files.  Unlike SysV semaphores there is no `SEM_UNDO` mechanism;
unlike unnamed POSIX semaphores the object survives the creating process.

Semaphores are counting: an initial value of `N` allows `N` callers to proceed
concurrently before blocking.  An initial value of `1` gives a binary mutex — only
one caller holds the semaphore at a time, which is how `thread_incr_psem` uses it.

Key syscalls: `sem_open(3)`, `sem_wait(3)` / `sem_trywait(3)` / `sem_timedwait(3)`,
`sem_post(3)`, `sem_getvalue(3)`, `sem_close(3)`, `sem_unlink(3)`.

TLPI reference: Chapter 53 (§53).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
TLPI book page: <https://man7.org/tlpi/>

---

## Why `libc` throughout

nix 0.29 (and 0.30–0.31) contain no named-semaphore wrappers — `sem_open`, `sem_wait`,
`sem_post`, `sem_getvalue`, `sem_close`, and `sem_unlink` are absent.  Every binary in
this crate therefore calls `libc` directly.

**Linux/glibc `SEM_FAILED` is `NULL`** (`(sem_t*)0`), not `(sem_t*)-1` as on some
other platforms.  The libc crate does not define `SEM_FAILED` for Linux.  All binaries
detect failure by comparing the `sem_open` return value with `std::ptr::null_mut()` via
a local `sem_failed()` helper:

```rust
fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}
```

---

## Binaries

### `psem_create` — [`src/bin/psem_create.rs`](src/bin/psem_create.rs)

**TLPI §53.3** | C source: [`psem_create.c`](https://man7.org/tlpi/code/online/dist/psem/psem_create.c.html)

Creates or opens a named semaphore.

```
Usage: psem_create [-cx] [-v value] /sem-name
  -c  O_CREAT   -x  O_EXCL   -v  initial value (default 0)
```

**Crate usage:**

- `libc::sem_open(name, flags, mode, value)` — variadic C function; when `O_CREAT` is
  set, two additional arguments (mode bits and initial unsigned integer value) are
  consumed from the va-list.  nix 0.29 has no wrapper; libc is required.
- `libc::sem_close(sem)` — releases the in-process reference to the semaphore object
  without removing the kernel name; the semaphore persists for other processes.

**Rust implementation notes:**

- `sem_create` is a standalone function (not a method) because there is no owning type
  that would add clarity; the result is a raw `*mut sem_t` whose lifetime is managed by
  the caller.
- `psem_create` uses `std::ptr::eq(sem, sem_failed())` for the `SEM_FAILED` check;
  the other binaries use plain `==` against `sem_failed()`.  Both are equivalent for
  thin pointers (`*mut sem_t`), but `ptr::eq` makes the intent unambiguous.
- Mode `0o600` (owner read/write) is the canonical permission for IPC objects that are
  not intentionally shared across users.

---

### `psem_wait` — [`src/bin/psem_wait.rs`](src/bin/psem_wait.rs)

**TLPI §53.5** | C source: [`psem_wait.c`](https://man7.org/tlpi/code/online/dist/psem/psem_wait.c.html)

Blocks until the semaphore value is greater than zero, then atomically decrements it
(the classical P / "proberen" operation).

```
Usage: psem_wait /sem-name
```

**Crate usage:**

- `libc::sem_open(name, O_RDWR)` — opens an existing semaphore; `O_RDWR` is required
  even for a wait-only caller because the kernel mutates the internal count.
- `libc::sem_wait(sem)` — blocking decrement; returns `-1` with `EINTR` if interrupted
  by a signal, requiring the caller to retry if `EINTR`-restart semantics are needed
  (this simple demo does not retry).
- `libc::sem_close(sem)` — always called after the operation to release the kernel
  reference, regardless of success or failure of `sem_wait`.

---

### `psem_trywait` — [`src/bin/psem_trywait.rs`](src/bin/psem_trywait.rs)

**TLPI §53.5** | C source: [`psem_trywait.c`](https://man7.org/tlpi/code/online/dist/psem/psem_trywait.c.html)

Non-blocking decrement.  If the semaphore value is zero, returns immediately with
`EAGAIN` instead of blocking.  Useful for polling-style resource acquisition.

```
Usage: psem_trywait /sem-name
```

**Crate usage:**

- `libc::sem_trywait(sem)` — non-blocking variant; returns `-1`/`EAGAIN` when value is
  zero.  No nix 0.29 wrapper exists; libc is required.

**Rust implementation notes:**

The test suite verifies both branches: a semaphore with initial value `1` (trywait
succeeds) and a semaphore with initial value `0` (trywait returns an error containing
`EAGAIN`).

---

### `psem_timedwait` — [`src/bin/psem_timedwait.rs`](src/bin/psem_timedwait.rs)

**TLPI §53.5** | C source: [`psem_timedwait.c`](https://man7.org/tlpi/code/online/dist/psem/psem_timedwait.c.html)

Timed blocking decrement.  Blocks until the value becomes positive or an absolute
deadline expires; returns `ETIMEDOUT` on expiry.

```
Usage: psem_timedwait /sem-name secs
```

**Crate usage:**

- `libc::clock_gettime(CLOCK_REALTIME, &mut now)` — `sem_timedwait` requires an
  **absolute** `timespec` measured against `CLOCK_REALTIME`, not a relative interval
  and not `CLOCK_MONOTONIC`.  The deadline is computed as `now.tv_sec + timeout_secs`.
- `libc::sem_timedwait(sem, &abs_timeout)` — waits up to the absolute deadline.
  Returns `-1`/`ETIMEDOUT` when the deadline passes with the value still zero.

**Rust implementation notes:**

- `&raw mut now` / `&raw const abs_timeout` are used for raw-pointer construction to
  satisfy Edition 2024's stricter temporary-lifetime rules and make the intent explicit.
- The test for the timeout path uses a 0-second deadline to avoid slowing the test
  suite while still exercising the `ETIMEDOUT` branch.

---

### `psem_post` — [`src/bin/psem_post.rs`](src/bin/psem_post.rs)

**TLPI §53.5** | C source: [`psem_post.c`](https://man7.org/tlpi/code/online/dist/psem/psem_post.c.html)

Atomically increments the semaphore value (the V / "verhogen" operation), waking one
blocked `sem_wait` caller if any are queued.  `sem_post(3)` is async-signal-safe and
may be called from signal handlers.

```
Usage: psem_post /sem-name
```

**Crate usage:**

- `libc::sem_post(sem)` — increment; if the value was zero and a thread is blocked in
  `sem_wait`, that thread is woken.  No nix 0.29 wrapper; libc is required.

**Rust implementation notes:**

The unit test verifies the increment by immediately reading back the value with
`libc::sem_getvalue` after a successful `psem_post` call and asserting it equals `1`.

---

### `psem_getvalue` — [`src/bin/psem_getvalue.rs`](src/bin/psem_getvalue.rs)

**TLPI §53.5** | C source: [`psem_getvalue.c`](https://man7.org/tlpi/code/online/dist/psem/psem_getvalue.c.html)

Reads the current integer count of a named semaphore and prints it to stdout.

```
Usage: psem_getvalue /sem-name
```

**Crate usage:**

- `libc::sem_open(name, O_RDONLY)` — opens for reading only; `sem_getvalue` does not
  mutate the semaphore, so read-only access is sufficient.
- `libc::sem_getvalue(sem, &mut val)` — fills the `i32` output argument.  On Linux,
  if the semaphore value is zero and threads are blocked in `sem_wait`, the returned
  value may be zero or a negative number (implementation-defined behaviour); the binary
  forwards whatever the kernel reports.

**Rust implementation notes:**

- `&raw mut val` is used for the out-pointer to make the mutation explicit and avoid
  the Edition 2024 temporary-lifetime ambiguity that arises with `&mut val` in some
  contexts.

---

### `psem_unlink` — [`src/bin/psem_unlink.rs`](src/bin/psem_unlink.rs)

**TLPI §53.3** | C source: [`psem_unlink.c`](https://man7.org/tlpi/code/online/dist/psem/psem_unlink.c.html)

Removes the named semaphore's filesystem entry.  Analogous to `unlink(2)` for files:
open descriptors (`*mut sem_t` handles) remain valid until each is closed; the
semaphore object is destroyed when the last descriptor is closed.

```
Usage: psem_unlink /sem-name
```

**Crate usage:**

- `libc::sem_unlink(name)` — removes the `/dev/shm/sem.<name>` backing file.  Returns
  `-1`/`ENOENT` if the name does not exist.  No nix 0.29 wrapper; libc is required.

**Rust implementation notes:**

The test verifies both the success path (unlink an existing semaphore) and the error
path (unlink a nonexistent name returns `Err`).

---

### `thread_incr_psem` — [`src/bin/thread_incr_psem.rs`](src/bin/thread_incr_psem.rs)

**TLPI §53.6** | C source: [`thread_incr_psem.c`](https://man7.org/tlpi/code/online/dist/psem/thread_incr_psem.c.html)

Demonstrates POSIX named semaphores as a mutex.  Two threads each increment a shared
counter `loops` times, using a binary semaphore (initial value `1`) to serialise access
to the critical section.

```
Usage: thread_incr_psem /sem-name loops
```

**Crate usage:**

- `libc::sem_open(name, O_CREAT | O_RDWR, 0o600, 1)` — creates the semaphore with
  value `1` (unlocked state for a binary mutex).
- `libc::sem_wait(sg.0)` / `libc::sem_post(sg.0)` — bracket the critical section in
  each thread iteration.
- `libc::sem_unlink(cname.as_ptr())` — called after all threads join to clean up the
  named object; the named semaphore outlives the process if not explicitly unlinked.

**Rust implementation notes:**

- `SemGuard` is a RAII wrapper around `*mut sem_t` that calls `sem_close` on `Drop`,
  preventing handle leaks even if a thread panics.
- `Arc<SemGuard>` is shared across both threads.  `unsafe impl Send` and
  `unsafe impl Sync` are required because `*mut sem_t` is neither by default; the
  safety invariant is that all access is serialised through `sem_wait`/`sem_post`.
- The counter uses `AtomicU64` with `Relaxed` ordering; correctness relies entirely on
  the semaphore mutex, not on the atomic ordering — this is intentional to match the
  pedagogical point of the TLPI example.
- The integration test spawns the binary with `loops = 1000` and asserts `stdout`
  contains `"2000"` (2 threads × 1000).

---

## Integration tests (`tests/integration.rs`)

The integration test `test_psem_lifecycle_create_getvalue_post_wait_unlink` exercises
the full lifecycle of a named semaphore end-to-end by composing the individual binaries
in sequence:

1. `psem_create -c -v 1` — create with value 1
2. `psem_getvalue` — assert output is `"1"`
3. `psem_trywait` — non-blocking decrement to 0
4. `psem_getvalue` — assert output is `"0"`
5. `psem_post` — increment back to 1
6. `psem_getvalue` — assert output is `"1"`
7. `psem_wait` — blocking decrement (returns immediately because value is 1)
8. `psem_timedwait secs=1` — timeout expected because value is now 0
9. `psem_unlink` — remove the semaphore

All semaphore names are scoped with the test-process PID
(`/tlpi-test-<pid>-psem`) to satisfy the `[D]` guardrail against IPC namespace
collisions.

A second test, `test_thread_incr_psem_completes_with_correct_count`, runs
`thread_incr_psem` with 1000 loops and asserts the final counter equals 2000.
