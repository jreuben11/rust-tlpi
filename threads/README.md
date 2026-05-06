# threads — POSIX Threads (TLPI §29–33)

POSIX threads on Linux are implemented by the kernel as tasks created via `clone(2)` with the flags
`CLONE_VM | CLONE_FILES | CLONE_SIGHAND | CLONE_THREAD | CLONE_FS | CLONE_SYSVSEM`. Each thread
shares the address space, file-descriptor table, signal handlers, and the thread group (`tgid`)
of the process that created it; each gets its own stack (allocated by the runtime), its own
`tid`, and its own signal mask.

The pthreads API (`libpthread`) is provided by glibc's NPTL implementation. Rust's standard
library wraps the same primitives; below is the mapping that applies throughout this chapter:

| POSIX / kernel concept | Rust stdlib equivalent | Notes |
|---|---|---|
| `pthread_create` → `clone(CLONE_VM|…)` | `std::thread::spawn` | stack size controlled by `Builder::stack_size` |
| `pthread_join` | `JoinHandle::join` | blocks the caller; returns the thread's return value |
| `pthread_detach` | drop `JoinHandle` without calling `join` | resources freed automatically on thread exit |
| `pthread_attr_setdetachstate` | `thread::Builder` + drop handle | `Builder` sets name/stack; detach = drop |
| `pthread_mutex_t` (default) | `std::sync::Mutex<T>` | futex-backed; panicking thread poisons the lock |
| `pthread_rwlock_t` | `std::sync::RwLock<T>` | futex-backed; allows N concurrent readers |
| `pthread_spinlock_t` | `AtomicU64::fetch_add` (hardware CAS/lock prefix) | no OS-level sleep; purely userspace |
| `pthread_cond_t` | `std::sync::Condvar` | spurious wakeups possible; always use a predicate |
| `pthread_barrier_t` | `std::sync::Barrier` | unblocks all threads when count is reached |
| `pthread_once_t` / `pthread_once` | `std::sync::Once::call_once` | exactly-once initialisation |
| `pthread_key_create` / `pthread_setspecific` (TSD) | `thread_local!` + `RefCell` | per-thread heap; freed on thread exit |
| `__thread` / `_Thread_local` (TLS) | `thread_local!` + `Cell` | per-thread static storage |
| `pthread_cancel` / cancellation points | cooperative `Arc<AtomicBool>` stop flag | Rust has no async cancellation; panic-unwind is the forced-exit path |
| `pthread_cleanup_push` / `pthread_cleanup_pop` | RAII `Drop` | destructors run on any exit path, including panics |
| `sem_init` / `sem_wait` / `sem_post` (unnamed POSIX semaphore) | `libc::sem_init` / `sem_wait` / `sem_post` | not in `std::sync`; nix 0.29 does not wrap unnamed semaphores |
| `futex(2)` (underlying kernel op) | `std::sync::Mutex` / `Condvar` internally | callers never see the futex op directly |
| `futex_waitv(2)` (Linux 5.16+) | `libc::syscall(SYS_futex_waitv)` | not yet in rustix or nix |

**Thread-safety model.** Rust's type system encodes shared-mutable state safety at compile time.
`Mutex<T>` bundles the lock and the data so the data is inaccessible without holding the guard.
`RwLock<T>` does the same for reader/writer separation. Panicking while holding a lock sets the
"poisoned" flag; subsequent `lock()` calls return `Err(PoisonError)`, making corruption visible.
`std::sync::Condvar` must always be used with a predicate loop (`wait_while`) because spurious
wakeups are permitted by POSIX and by the Linux futex implementation.

TLPI reference: Chapters 29–33 (§29–§33).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
Book home page: https://man7.org/tlpi/

---

## Binaries

### `simple_thread` — [`src/bin/simple_thread.rs`](src/bin/simple_thread.rs)
**TLPI §29.1** | C source: [`simple_thread.c`](https://man7.org/tlpi/code/online/dist/threads/simple_thread.c.html)

Basic thread lifecycle: create, run, and join.

**Crate usage:**
- `std::thread::spawn(|| { … })` — calls `pthread_create` under the hood, which issues
  `clone(CLONE_VM | CLONE_FILES | CLONE_SIGHAND | CLONE_THREAD | CLONE_SETTLS | …)`. The closure
  is moved into the new thread; the return value is wrapped in `JoinHandle<usize>`.
- `JoinHandle::join()` — blocks the calling thread on `pthread_join(tid, &retval)`. The thread's
  return value (here `s.len()`) is delivered back to the caller through a channel internal to
  the `JoinHandle`.

---

### `thread_incr` — [`src/bin/thread_incr.rs`](src/bin/thread_incr.rs)
**TLPI §30.1** | C source: [`thread_incr.c`](https://man7.org/tlpi/code/online/dist/threads/thread_incr.c.html)

Demonstrates lost updates caused by an unsynchronised read-modify-write. Two threads each
perform `load` + `store` on a shared counter without holding any lock. The gap between the two
operations is a data race window; concurrent writes overwrite each other's increments, so the
final counter value is typically much less than `2 × loops`.

**Crate usage:**
- `AtomicU64` with `Ordering::Relaxed` on separate `load` / `store` — intentionally *not* a
  single `fetch_add`; this reproduces the non-atomic C `volatile int` RMW. The `Relaxed` ordering
  prevents undefined behaviour under Rust's memory model (unlike C's `volatile`, which has no
  atomicity guarantee) while still allowing the load and store to be torn apart by the scheduler.
- `std::thread::spawn` — two threads race on `GLOB` without any synchronisation.

---

### `thread_incr_mutex` — [`src/bin/thread_incr_mutex.rs`](src/bin/thread_incr_mutex.rs)
**TLPI §30.1** | C source: [`thread_incr_mutex.c`](https://man7.org/tlpi/code/online/dist/threads/thread_incr_mutex.c.html)

Fixes the lost-update problem with a `Mutex`. Every read-modify-write happens inside the
critical section delimited by `lock()` / `MutexGuard` drop, so the final value is exactly
`2 × loops`.

**Crate usage:**
- `std::sync::Mutex<u64>` — wraps a Linux futex. `lock()` calls `FUTEX_WAIT` if the lock is
  contended; the kernel suspends the caller until the lock holder calls `FUTEX_WAKE` on unlock.
  The Rust wrapper enforces the lock/data coupling: the counter is only accessible through the
  `MutexGuard` dereference.
- `Arc<Mutex<u64>>` — reference-counted pointer to let both threads share ownership. `Arc::clone`
  increments the reference count atomically; the mutex is freed when the count drops to zero.
- `MutexGuard` drop — releasing the lock is implicit when the guard goes out of scope, unlike C's
  `pthread_mutex_unlock` which requires an explicit call.

---

### `thread_incr_rwlock` — [`src/bin/thread_incr_rwlock.rs`](src/bin/thread_incr_rwlock.rs)
**TLPI §30.3** | C source: [`thread_incr_rwlock.c`](https://man7.org/tlpi/code/online/dist/threads/thread_incr_rwlock.c.html)

Counter protected by `RwLock`. Both threads acquire write locks (`write()`), so correctness is
identical to the mutex variant. The pedagogical point is showing `RwLock` as a drop-in replacement;
in a workload with many readers and few writers the read-lock path (`read()`) allows parallelism.

**Crate usage:**
- `std::sync::RwLock<u64>` — maps to `pthread_rwlock_t`. On Linux (glibc NPTL) this is also
  futex-backed. `write()` acquires the exclusive write lock; `read()` acquires a shared read lock.
  Multiple threads may hold a read lock simultaneously; a write lock is exclusive against all
  readers and writers.
- `RwLockWriteGuard` drop — equivalent to `pthread_rwlock_unlock`.

---

### `thread_incr_spinlock` — [`src/bin/thread_incr_spinlock.rs`](src/bin/thread_incr_spinlock.rs)
**TLPI §30.3** (spinlock supplement) | C source: [`thread_incr_spinlock.c`](https://man7.org/tlpi/code/online/dist/threads/thread_incr_spinlock.c.html)

Replaces `pthread_spinlock_t` with a single `AtomicU64::fetch_add`. A spinlock in POSIX spins
in userspace (no kernel sleep) until the lock is free; Rust's lock-free atomic RMW is strictly
cheaper — the hardware's lock-prefix instruction (or LL/SC) makes the increment indivisible with
no spinning at all.

**Crate usage:**
- `AtomicU64::fetch_add(1, Ordering::SeqCst)` — emitted as a single `LOCK XADD` (x86-64) or
  equivalent, which the hardware executes atomically. No thread can observe a partial increment.
  `SeqCst` provides a total order across all atomic operations in all threads, matching the
  sequential-consistency implied by a correct spinlock.
- `Arc<AtomicU64>` — shared ownership without a mutex, since `AtomicU64` is `Send + Sync`.

---

### `thread_incr_psem_unnamed` — [`src/bin/thread_incr_psem.rs`](src/bin/thread_incr_psem.rs)
**TLPI §30.2** (semaphore variant) | C source: [`thread_incr_psem.c`](https://man7.org/tlpi/code/online/dist/threads/thread_incr_psem.c.html)

Uses a POSIX unnamed semaphore (value 1) as a mutex. `sem_wait` decrements the semaphore,
blocking if the value is zero; `sem_post` increments it and wakes a waiter. Because nix 0.29
does not wrap unnamed semaphores, all calls go through `libc` directly.

**Crate usage:**
- `libc::sem_init(sem, pshared=0, value=1)` — initialises an unnamed semaphore with a count of 1.
  `pshared=0` means the semaphore is shared between threads of the same process (not between
  processes via shared memory). The kernel maintains the waiter queue using a futex.
- `libc::sem_wait(sem)` — atomically decrements the count; if the count was already zero the
  calling thread blocks in the kernel (`FUTEX_WAIT`).
- `libc::sem_post(sem)` — atomically increments the count and wakes at most one waiter
  (`FUTEX_WAKE`).
- `libc::sem_destroy(sem)` — called from `Drop::drop`; releases kernel resources. Failing to call
  this leaks the futex waiter state.
- `Box<libc::sem_t>` — heap-allocates the `sem_t` so its address is stable for the lifetime of
  the `Semaphore` wrapper. The kernel stores the `sem_t` state in-process (for `pshared=0`);
  moving the memory would corrupt the internal futex word.
- `unsafe impl Send for Semaphore` / `unsafe impl Sync for Semaphore` — manually asserted because
  `libc::sem_t` is not `Send`/`Sync` by default; correctness depends on the invariant that
  `sem_wait`/`sem_post` guarantee mutual exclusion.

---

### `thread_multijoin` — [`src/bin/thread_multijoin.rs`](src/bin/thread_multijoin.rs)
**TLPI §30.4** | C source: [`thread_multijoin.c`](https://man7.org/tlpi/code/online/dist/threads/thread_multijoin.c.html)

Joins multiple threads as they terminate, without blocking on a specific order. The C original
uses `pthread_cond_signal` to notify the main thread when any worker transitions to
`TERMINATED`. This Rust port uses `Arc<(Mutex<Vec<State>>, Condvar)>`.

**Crate usage:**
- `std::sync::Condvar` — wraps `pthread_cond_t`. `wait_while(guard, predicate)` atomically
  releases the mutex and blocks on `FUTEX_WAIT`; it reacquires the mutex before returning.
  The predicate loop inside `wait_while` handles spurious wakeups: the thread re-checks the
  condition on every wake.
- `Condvar::notify_one()` — issues `FUTEX_WAKE` for one waiter; mirrors `pthread_cond_signal`.
- `Mutex<Vec<State>>` — the state vector is protected so that a worker's transition from
  `Alive` to `Terminated` is visible to the main thread without a data race.
- `drop(states)` before `notify_one()` in the worker — avoiding a `notify` while the consumer
  holds the lock is not strictly required for correctness (the consumer will re-check the
  predicate) but prevents the consumer from waking and immediately blocking again.

---

### `thread_cancel` — [`src/bin/thread_cancel.rs`](src/bin/thread_cancel.rs)
**TLPI §32.1** | C source: [`thread_cancel.c`](https://man7.org/tlpi/code/online/dist/threads/thread_cancel.c.html)

Models `pthread_cancel` with a cooperative stop flag. POSIX cancellation delivers a deferred
cancellation request that interrupts the target thread at the next cancellation point
(e.g. `sleep`, `read`, `pthread_cond_wait`). Rust has no equivalent: there is no mechanism
to interrupt a thread from outside. The idiomatic replacement is a shared `AtomicBool` that
the worker checks in its loop.

**Crate usage:**
- `Arc<AtomicBool>` — the stop flag. The main thread writes `true` with `Ordering::Relaxed`;
  the worker polls with `Ordering::Relaxed`. `Relaxed` is sufficient here because the only
  requirement is that the store eventually becomes visible to the loader; there is no other
  data that needs to be synchronized across this happens-before edge.
- `std::thread::sleep(Duration)` — calls `nanosleep(2)`. In the POSIX model, `nanosleep` is a
  cancellation point; here it simply introduces a delay between flag checks.

---

### `thread_cleanup` — [`src/bin/thread_cleanup.rs`](src/bin/thread_cleanup.rs)
**TLPI §32.2** | C source: [`thread_cleanup.c`](https://man7.org/tlpi/code/online/dist/threads/thread_cleanup.c.html)

Shows how RAII `Drop` replaces `pthread_cleanup_push` / `pthread_cleanup_pop`. In POSIX,
cleanup handlers are called when a thread exits due to cancellation or `pthread_exit`. Rust
runs destructors on every exit path (normal return, panic, or any early return), so `Drop` is
strictly more powerful.

**Crate usage:**
- `struct Buffer` with `impl Drop` — the destructor prints deallocation messages and is called
  automatically when the `Buffer` goes out of scope, regardless of the exit path. This models
  the heap-allocation cleanup in the C demo.
- `std::sync::Condvar::wait_while` — the worker waits for the condition variable; when signaled,
  both the `Buffer` and the `MutexGuard` (returned by `wait_while`) are dropped in reverse
  declaration order by Rust's scope rules.
- `MutexGuard` (implicit from `wait_while`) — released automatically; equivalent to the
  `pthread_mutex_unlock` that the C cleanup handler performs.

---

### `detached_attrib` — [`src/bin/detached_attrib.rs`](src/bin/detached_attrib.rs)
**TLPI §29.2** | C source: [`detached_attrib.c`](https://man7.org/tlpi/code/online/dist/threads/detached_attrib.c.html)

Creates a thread in detached state using `thread::Builder`. In pthreads,
`pthread_attr_setdetachstate(PTHREAD_CREATE_DETACHED)` tells the kernel to release the thread's
resources (stack, TCB) immediately when it exits, without waiting for `pthread_join`. Rust
models detachment by dropping the `JoinHandle` without calling `join`.

**Crate usage:**
- `std::thread::Builder::new().name("detached").spawn(|| { … })` — `Builder` sets thread
  attributes before the `clone` call; the name is stored in the TCB and visible in
  `/proc/<pid>/task/<tid>/comm`.
- `drop(handle)` — releasing the `JoinHandle` without joining. The kernel detaches the thread;
  its exit status is discarded and resources are reclaimed on thread exit. This is equivalent to
  calling `pthread_detach(tid)` after creation, or using `PTHREAD_CREATE_DETACHED` at creation
  time.

---

### `prod_condvar` — [`src/bin/prod_condvar.rs`](src/bin/prod_condvar.rs)
**TLPI §30.2** | C source: [`prod_condvar.c`](https://man7.org/tlpi/code/online/dist/threads/prod_condvar.c.html)

Producer/consumer synchronisation using `Condvar`. Each producer thread sleeps 1 ms per unit,
increments a shared `avail` counter, then calls `notify_one`. The consumer waits on the
`Condvar` and drains all available units before looping.

**Crate usage:**
- `Arc<(Mutex<u64>, Condvar)>` — standard Rust idiom for sharing a mutex/condvar pair. The
  tuple is shared by reference count; no separate `pthread_mutex_t` + `pthread_cond_t` pointers
  are needed.
- `Condvar::wait_while(guard, |a| *a == 0)` — atomically releases the mutex and enters
  `FUTEX_WAIT`; re-acquires the mutex when `notify_one` fires. The predicate re-checks `avail`
  on every wakeup, handling spurious wakeups. Equivalent to `while (avail == 0) pthread_cond_wait`.
- `Condvar::notify_one()` — `FUTEX_WAKE` for one waiter; mirrors `pthread_cond_signal`.
- `MutexGuard` scope — the guard is dropped at the end of the inner block, releasing the lock
  before the consumer processes the batch; this allows producers to re-acquire the lock
  without contention.

---

### `prod_no_condvar` — [`src/bin/prod_no_condvar.rs`](src/bin/prod_no_condvar.rs)
**TLPI §30.1** (comparison) | C source: [`prod_no_condvar.c`](https://man7.org/tlpi/code/online/dist/threads/prod_no_condvar.c.html)

Negative example: producer/consumer with a busy-wait polling loop instead of a `Condvar`.
The consumer re-acquires the `Mutex` on every iteration regardless of whether items are
available, wasting CPU time and causing high lock contention.

**Crate usage:**
- `Mutex<u64>` acquired in a tight loop — each iteration calls `FUTEX_WAIT` if contended, but
  even in the uncontended case the repeated `lock()` / `unlock()` cycles consume CPU and cause
  unnecessary kernel transitions.
- No `Condvar` — the absence is the point of the example. Compare with `prod_condvar` which
  replaces the polling with a single `FUTEX_WAIT` that sleeps until a producer signals.

---

### `one_time_init` — [`src/bin/one_time_init.rs`](src/bin/one_time_init.rs)
**TLPI §31.1** | C source: [`one_time_init.c`](https://man7.org/tlpi/code/online/dist/threads/one_time_init.c.html)

Demonstrates `pthread_once` semantics: a function is called exactly once across all threads,
even under concurrent access.

**Crate usage:**
- `static INIT: Once = Once::new()` — a zero-initialized static; the `Once` state machine is
  stored as a single `AtomicUsize` that transitions through `Incomplete → Running → Complete`.
- `Once::call_once(f)` — if the state is `Incomplete`, atomically transitions to `Running`,
  executes `f`, then transitions to `Complete`. Concurrent callers that observe `Running` spin
  briefly (yielding the CPU) and then return after the state reaches `Complete`. The kernel
  `futex` op is used in the contended path to sleep the waiter rather than spin indefinitely.
  This is the exact semantics of `pthread_once`.

---

### `pthread_barrier_demo` — [`src/bin/pthread_barrier_demo.rs`](src/bin/pthread_barrier_demo.rs)
**TLPI §30.7** (barrier supplement) | C source: [`pthread_barrier_demo.c`](https://man7.org/tlpi/code/online/dist/threads/pthread_barrier_demo.c.html)

Demonstrates `pthread_barrier_t` semantics: all threads block at the barrier until the last
one arrives, then all are released simultaneously.

**Crate usage:**
- `std::sync::Barrier::new(num_threads)` — creates a barrier that requires exactly
  `num_threads` arrivals before any thread is unblocked. Internally uses a `Mutex` + `Condvar`
  pair; the implementation counters are protected by the mutex.
- `Barrier::wait()` — each caller enters the barrier. When the last thread arrives the internal
  `Condvar::notify_all()` call wakes all waiters (`FUTEX_WAKE_OP` on all). Returns a
  `BarrierWaitResult`; `is_leader()` returns `true` for exactly one thread (analogous to
  `PTHREAD_BARRIER_SERIAL_THREAD`).

---

### `strerror` — [`src/bin/strerror.rs`](src/bin/strerror.rs)
**TLPI §31.1** | C source: [`strerror.c`](https://man7.org/tlpi/code/online/dist/threads/strerror.c.html)

Demonstrates the thread-safety problem with the classic C `strerror(3)` (single static buffer)
and shows that Rust's `std::io::Error::from_raw_os_error(err).to_string()` is thread-safe by
construction: each call allocates a fresh `String` on the heap.

**Crate usage:**
- `std::io::Error::from_raw_os_error(err)` — converts a raw `errno` value to an `io::Error`
  without any syscall. The underlying implementation calls `strerror_r` (the reentrant variant)
  or the equivalent, then copies the result into a freshly allocated `String`.
- `libc::EINVAL` / `libc::EPERM` — raw `errno` constants; `libc` is the source of truth for
  Linux error numbers.
- No shared buffer — because `to_string()` allocates per call, concurrent calls in different
  threads never alias; Rust's ownership model makes this impossible.

---

### `strerror_tsd` — [`src/bin/strerror_tsd.rs`](src/bin/strerror_tsd.rs)
**TLPI §31.3** | C source: [`strerror_tsd.c`](https://man7.org/tlpi/code/online/dist/threads/strerror_tsd.c.html)

Models the C TSD (thread-specific data) pattern: `pthread_key_create` allocates a key;
`pthread_setspecific` / `pthread_getspecific` associate a per-thread value with that key.
Rust's `thread_local!` macro provides the same semantics without explicit key management.

**Crate usage:**
- `thread_local! { static BUF: RefCell<String> = … }` — the runtime allocates a separate
  `String` instance for each thread on first access. The storage is freed when the thread exits
  (mirroring the destructor registered with `pthread_key_create`).
- `RefCell<String>` — provides interior mutability without a lock, because TLS storage is
  per-thread and therefore never shared between threads. Equivalent to writing into the
  thread-specific buffer in C.
- `BUF.with_borrow_mut(|buf| { … })` — accesses the thread-local value within a closure;
  the `RefCell` borrow is checked at runtime to detect reentrancy bugs (analogous to the
  undefined behaviour in C when a cleanup function calls back into the same TSD slot).
- `libc::EINVAL` / `libc::EPERM` — error constants used to select the error message.

---

### `strerror_tls` — [`src/bin/strerror_tls.rs`](src/bin/strerror_tls.rs)
**TLPI §31.4** | C source: [`strerror_tls.c`](https://man7.org/tlpi/code/online/dist/threads/strerror_tls.c.html)

Models the C `__thread` / `_Thread_local` pattern: a per-thread variable with static storage
duration and automatic per-thread initialisation. Unlike TSD, `__thread` variables are
addressed via a fixed offset into the TLS block (stored at `fs:0` on x86-64); there is no
key lookup. `thread_local!` hides this implementation detail.

**Crate usage:**
- `thread_local! { static BUF: Cell<[u8; 256]> }` — a fixed-size 256-byte array per thread,
  mirroring `static __thread char buf[256]` in C. `Cell<T>` (instead of `RefCell<T>`) is used
  because the array is replaced wholesale (`buf.set(arr)`) rather than mutated in place;
  `Cell` has zero runtime overhead.
- `BUF.with(|buf| { … })` — accesses the `Cell` inside a closure with a reference to the
  thread-local; this is the only way to touch `thread_local!` storage from outside the
  declaring module.

---

### `strerror_test` — [`src/bin/strerror_test.rs`](src/bin/strerror_test.rs)
**TLPI §31.2** | C source: [`strerror_test.c`](https://man7.org/tlpi/code/online/dist/threads/strerror_test.c.html)

Concurrency stress test for `strerror` thread-safety. The main thread saves a pointer to its
`strerror(EINVAL)` result, spawns a second thread that calls `strerror(EPERM)`, and checks
after joining that the main thread's string was not overwritten. In C with a non-reentrant
`strerror`, the two calls share a static buffer and the second call corrupts the first result.

**Crate usage:**
- `std::io::Error::from_raw_os_error` — allocates independently; the main thread's `String`
  and the spawned thread's `String` live at different heap addresses. Printing `str.as_ptr()`
  shows the two distinct pointers.
- `libc::EINVAL` / `libc::EPERM` — raw errno values; `libc` provides these portably across
  Linux architectures.

---

### `thread_lock_speed` — [`src/bin/thread_lock_speed.rs`](src/bin/thread_lock_speed.rs)
**TLPI §33** (supplementary) | C source: [`thread_lock_speed.c`](https://man7.org/tlpi/code/online/dist/threads/thread_lock_speed.c.html)

Microbenchmark comparing three synchronisation primitives: `Mutex`, `AtomicU64`, and `RwLock`.
Corresponds to the C benchmark of `pthread_mutex_t` vs `pthread_spinlock_t`.

**Crate usage:**
- `std::sync::Mutex<u64>` (bench_mutex) — each increment is two futex syscalls in the
  contended case (`FUTEX_WAIT` + `FUTEX_WAKE`); in the uncontended case the lock/unlock is a
  CAS with no syscall.
- `AtomicU64::fetch_add(1, SeqCst)` (bench_atomic) — single `LOCK XADD` instruction; no
  kernel involvement. Fastest for pure increment workloads; thread-safe without ever entering
  the kernel.
- `std::sync::RwLock<u64>` (bench_rwlock) — more complex internal state than `Mutex`; for
  exclusive writes (`write()`) it has higher overhead than a plain mutex due to the need to
  drain all readers before granting the write lock.
- `Instant::now()` / `elapsed()` — measures wall-clock time using `clock_gettime(CLOCK_MONOTONIC)`.

---

### `futex_waitv` — [`src/bin/futex_waitv.rs`](src/bin/futex_waitv.rs)
**TLPI (new)** | Linux 5.16+ syscall

Demonstrates `futex_waitv(2)`: waiting on a set of futexes simultaneously, analogous to
`select`/`epoll` but for in-process integer variables. A background thread wakes `futex[1]`;
the main thread calls `futex_waitv` and learns which futex triggered. Not yet wrapped by
rustix or nix; called via `libc::syscall`.

**Crate usage:**
- `#[repr(C)] struct FutexWaitV { val, uaddr, flags, reserved }` — the kernel-defined
  `futex_waitv` struct from `<linux/futex.h>`. `#[repr(C)]` is mandatory: the kernel accesses
  the struct layout directly via the syscall ABI.
- `libc::syscall(SYS_futex_waitv, waiters.as_ptr(), len, flags, timeout, clock)` — raw
  `futex_waitv(2)` invocation. The kernel compares each `futex_waitv.val` against the current
  value at `uaddr`; if all values still match, the thread sleeps. When any futex value changes
  and a `FUTEX_WAKE` is issued, `futex_waitv` returns the index of the triggered futex.
- `libc::syscall(SYS_futex, ptr, FUTEX_WAKE | FUTEX_PRIVATE_FLAG, INT_MAX)` — standard
  `futex(2)` wake issued by the background thread after updating `f1`. `FUTEX_PRIVATE_FLAG`
  allows the kernel to optimize by skipping the global hash table lookup (the futex is known
  to be private to this process).
- `AtomicU32` for `f0` / `f1` — the futex word must be an aligned 32-bit integer; `AtomicU32`
  provides `as_ptr()` (stable address via heap-pinned `Arc`) and the `SeqCst` store ensures
  the value update is visible before the `FUTEX_WAKE` syscall.
- `FUTEX_32 | 128` (`FUTEX_WAITV_PRIVATE`) — the `flags` field in each `FutexWaitV` entry;
  `FUTEX_32` specifies a 32-bit futex word, `| 128` adds `FUTEX_PRIVATE_FLAG` for the
  per-entry scope.
