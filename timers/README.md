# timers — POSIX Timers and Clocks (TLPI §23)

Rust ports of the Chapter 23 timer examples from *The Linux Programming Interface* (Kerrisk, 2010).

This chapter covers three generations of Linux timer APIs:

- **Classic interval timers** (`setitimer(2)`) — one timer per type per process, microsecond resolution, signal delivery via `ITIMER_REAL` / `ITIMER_VIRTUAL` / `ITIMER_PROF`.
- **POSIX per-process timers** (`timer_create(2)`, `timer_settime(2)`) — multiple independent timers per process, nanosecond resolution, configurable notification: `SIGEV_SIGNAL`, `SIGEV_THREAD`, or `SIGEV_NONE`.
- **`timerfd`** — Linux-specific; delivers timer expirations as readable events on a file descriptor, enabling clean integration with `epoll`/`select`/`poll` event loops.
- **High-resolution sleep** (`nanosleep(2)`, `clock_nanosleep(2)`) — sleep with nanosecond precision against a chosen clock source; `TIMER_ABSTIME` eliminates drift in periodic loops.
- **`select(2)` with timeout** — the canonical pattern for a "read with deadline" without installing any signal handler.

TLPI reference: Chapter 23 (§23).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI book home: https://man7.org/tlpi/

---

## Binaries

### `t_nanosleep` — [`src/bin/t_nanosleep.rs`](src/bin/t_nanosleep.rs)

**TLPI §23.4** | C source: [`t_nanosleep.c`](https://man7.org/tlpi/code/online/dist/timers/t_nanosleep.c.html)

Demonstrates `nanosleep(2)`, the POSIX replacement for `sleep(3)` and `usleep(3)`.
`nanosleep` takes a `struct timespec` (whole seconds + nanoseconds) and suspends the
calling thread.  If a signal arrives before the sleep expires the call returns `-1` with
`errno = EINTR`, and the kernel fills a second `timespec` argument — the *remainder* —
with how much time was left.

The implementation loops: on `EINTR` it copies `rem` into the request and restarts, so the
total sleep across all restarts equals the originally requested duration.  This is the
textbook "retry on EINTR" pattern.

`nanosleep` always measures *relative* real time.  Calling it in a tight periodic loop
accumulates drift equal to the interrupt-handling latency on every restart.  For
drift-free periodic wakeups, use `clock_nanosleep` with `TIMER_ABSTIME` (see
`t_clock_nanosleep` below).

**Crate usage:**
- `libc::nanosleep` — no rustix or nix wrapper for the raw two-`timespec` form needed here (the `rem` output argument requires direct libc access); called via `unsafe` with `&raw const` / `&raw mut` to avoid creating references to potentially-uninitialised memory.
- `libc::timespec` — `tv_sec` + `tv_nsec` struct matching the kernel ABI.
- `libc::EINTR` — the errno value returned when a signal interrupts a blocking syscall.

---

### `t_clock_nanosleep` — [`src/bin/t_clock_nanosleep.rs`](src/bin/t_clock_nanosleep.rs)

**TLPI §23.6** | C source: [`t_clock_nanosleep.c`](https://man7.org/tlpi/code/online/dist/timers/t_clock_nanosleep.c.html)

Demonstrates `clock_nanosleep(2)`, which extends `nanosleep(2)` in two ways:

1. **Clock selection** — the caller names the clock source (`CLOCK_REALTIME`,
   `CLOCK_MONOTONIC`, etc.); `nanosleep` always uses real time.
2. **Absolute wakeup time** (`TIMER_ABSTIME`) — instead of sleeping for a duration,
   the call sleeps *until* a given point on the chosen clock.  In a periodic loop the
   next wakeup is computed as `next += period`, so interrupt latency never accumulates.

When the `abs` argument is present the program reads the current time with
`rustix::time::clock_gettime`, adds the requested offset, and passes the result as an
absolute target.  Without `abs` the call behaves like `nanosleep`.

**Crate usage:**
- `nix::time::clock_nanosleep(ClockId, ClockNanosleepFlags, &TimeSpec)` — the nix wrapper for `clock_nanosleep(2)`; returns `Ok(())` on success, `Err(Errno)` on failure.
- `nix::time::ClockNanosleepFlags::TIMER_ABSTIME` — flag that switches the second argument from a relative duration to an absolute clock value; without this flag the semantics are identical to `nanosleep(2)`.
- `nix::time::ClockId::CLOCK_REALTIME` — the wall-clock source, suitable for absolute wakeups.
- `rustix::time::clock_gettime(ClockId::Realtime)` — reads the current value of `CLOCK_REALTIME` to compute the absolute wakeup target; returns a `Timespec` directly (no error path because this syscall always succeeds on supported kernels).

---

### `demo_timerfd` — [`src/bin/demo_timerfd.rs`](src/bin/demo_timerfd.rs)

**TLPI §23.8** | C source: [`demo_timerfd.c`](https://man7.org/tlpi/code/online/dist/timers/demo_timerfd.c.html)

Demonstrates the Linux-specific `timerfd` API, which delivers timer expirations via an
ordinary file descriptor.  The key advantage over `SIGALRM` or POSIX timer signals: the
fd can be monitored with `epoll`, `select`, or `poll` alongside network sockets and
other I/O — no signal handlers, no async-signal-safety constraints.

The lifecycle is:

1. `timerfd_create(clockid, flags)` → returns a new fd backed by the specified clock.
2. `timerfd_settime(fd, flags, &itimerspec)` → arms the timer.
   - `it_value` sets the initial expiry (relative from now, or absolute with `TFD_TIMER_ABSTIME`).
   - `it_interval` sets the repeat period; zero means one-shot.
3. `read(fd, buf, 8)` → blocks until the next expiry, then returns an 8-byte
   native-endian `u64` holding the number of expirations that occurred since the last
   read.  If the process was preempted between expirations, the count accumulates —
   this is the *overrun counter* at the fd level.  An `epoll` loop uses this count to
   detect missed ticks.

The binary first arms a one-shot 100 ms timer, reads the single expiration, then
re-arms as a periodic 50 ms timer and reads three more expirations.

**Crate usage:**
- `rustix::time::timerfd_create(TimerfdClockId, TimerfdFlags)` — wraps `timerfd_create(2)`; `TimerfdFlags::CLOEXEC` ensures the fd is not inherited across `execve`.
- `rustix::time::timerfd_settime(&fd, TimerfdTimerFlags, &Itimerspec)` — wraps `timerfd_settime(2)`; the flags argument accepts `TFD_TIMER_ABSTIME` for absolute-time arming.
- `rustix::time::{Itimerspec, Timespec}` — type-safe wrappers around the kernel `itimerspec` / `timespec` structs.
- `rustix::io::read(&fd, &mut buf)` — issues `read(2)` on the timerfd; blocks until expiry and fills the 8-byte buffer with the expiration count.
- `u64::from_ne_bytes(buf)` — interprets the 8-byte read result as a native-endian integer; the kernel always writes in host byte order.

---

### `real_timer` — [`src/bin/real_timer.rs`](src/bin/real_timer.rs)

**TLPI §23.1** | C source: [`real_timer.c`](https://man7.org/tlpi/code/online/dist/timers/real_timer.c.html)

Demonstrates `setitimer(2)` with `ITIMER_REAL`, the traditional (pre-POSIX) interval
timer API.  `ITIMER_REAL` counts wall-clock time and delivers `SIGALRM` on each
expiration.

`setitimer` arms the timer with an `itimerval` struct (microsecond resolution):
- `it_value` — time until the first expiry; setting it to zero disarms the timer.
- `it_interval` — repeat period; zero means one-shot.

Only one `ITIMER_REAL` timer can be active per process at a time.  `setitimer`
supersedes the older `alarm(2)` syscall (which provides only a one-shot SIGALRM with
one-second resolution) and was itself superseded by `timer_create(2)` (nanosecond
resolution, multiple timers).

The signal handler uses a process-wide `AtomicU32` counter: async-signal-safety
requires that signal handlers perform only operations guaranteed safe in the POSIX
async-signal-safe function list.  Atomic stores and loads satisfy this constraint
because they compile to single instructions with no libc involvement.

`nix::unistd::pause()` suspends the process until any signal arrives, avoiding a
busy-wait spin between `SIGALRM` deliveries.

**Crate usage:**
- `libc::setitimer(libc::ITIMER_REAL, &itimerval, null_mut())` — arms/disarms the real-time interval timer; the third argument receives the previous timer value (unused here).
- `libc::itimerval` / `libc::timeval` — `tv_sec` + `tv_usec` structs matching the kernel ABI; `setitimer` uses microseconds, not nanoseconds.
- `nix::sys::signal::sigaction(Signal::SIGALRM, &SigAction)` — installs the `SIGALRM` handler with `SA_RESTART` so that any slow syscalls interrupted by the signal are automatically restarted.
- `nix::unistd::pause()` — wraps `pause(2)`; returns when any signal is delivered, allowing the main loop to check the counter without spinning.

---

### `ptmr_sigev_signal` — [`src/bin/ptmr_sigev_signal.rs`](src/bin/ptmr_sigev_signal.rs)

**TLPI §23.6 / §23.6.1** | C source: [`ptmr_sigev_signal.c`](https://man7.org/tlpi/code/online/dist/timers/ptmr_sigev_signal.c.html)

Demonstrates the most common POSIX per-process timer notification mode: `SIGEV_SIGNAL`.

`timer_create(2)` creates a per-process timer backed by a specified clock.  It accepts
a `sigevent` struct that describes how expiration is reported.  With `SIGEV_SIGNAL`,
the kernel delivers a configured real-time or standard signal.  Unlike `alarm(2)` and
`setitimer`, a process may create many independent POSIX timers simultaneously, each
targeting a different signal.  The `si_value` field in `siginfo_t` passed to the handler
can carry a caller-defined integer or pointer, allowing a single signal number to
multiplex multiple timers.

`timer_settime(2)` arms the timer.  `Expiration::Interval` sets both `it_value`
(initial expiry) and `it_interval` (repeat period) to the same 500 ms duration,
producing a repeating timer.

`nix::unistd::pause()` suspends until `SIGALRM` is delivered, avoiding a busy-wait.

**Crate usage:**
- `nix::sys::signal::SigEvent::new(SigevNotify::SigevSignal { signal, si_value })` — constructs the `sigevent` struct that `timer_create` uses; `SigevSignal` maps to `SIGEV_SIGNAL` in the kernel ABI.
- `nix::sys::timer::Timer::new(ClockId, SigEvent)` — calls `timer_create(2)`; returns an RAII `Timer` handle that calls `timer_delete(2)` on drop.
- `nix::sys::timer::Timer::set(Expiration, TimerSetTimeFlags)` — calls `timer_settime(2)`; `Expiration::Interval(TimeSpec)` sets both initial delay and repeat period.
- `nix::sys::signal::sigaction` — installs the async-signal-safe `SIGALRM` handler with `SA_RESTART`.
- `nix::unistd::pause()` — wraps `pause(2)`, yielding the CPU between signal deliveries.

---

### `ptmr_sigev_thread` — [`src/bin/ptmr_sigev_thread.rs`](src/bin/ptmr_sigev_thread.rs)

**TLPI §23.6 / §23.6.2** | C source: [`ptmr_sigev_thread.c`](https://man7.org/tlpi/code/online/dist/timers/ptmr_sigev_thread.c.html)

Demonstrates the `SIGEV_THREAD` POSIX timer notification mode, wherein each timer
expiration invokes a user function in a newly created thread.

The nix 0.29 crate does not expose `SIGEV_THREAD` (it has no `SigevThread` variant in
`SigevNotify`).  This implementation uses the idiomatic POSIX multi-threaded alternative
— the *signal thread* pattern:

1. **Block `SIGUSR1` in the main thread** with `pthread_sigmask(SIG_BLOCK, ...)`.  
   Because signal masks are per-thread and inherited on thread creation, the dedicated
   notification thread must be spawned *after* the block so that it also inherits the
   blocked mask — `sigwait` will then be the only consumer.
2. **Spawn a notification thread** that loops on `SigSet::wait()` (`sigwait(3)`).
   `sigwait` atomically dequeues a pending signal from the blocked set; it is not a
   signal handler and has no async-signal-safety constraints.
3. **Create a `SIGEV_SIGNAL` timer** targeting `SIGUSR1`.  Each 500 ms expiration
   deposits a `SIGUSR1` into the process's signal queue; the notification thread dequeues
   it and increments the expiry counter.

This pattern avoids all async-signal-safety hazards while closely mimicking
`SIGEV_THREAD` semantics.

**Crate usage:**
- `nix::sys::signal::pthread_sigmask(SigmaskHow::SIG_BLOCK, Some(&mask), None)` — wraps `pthread_sigmask(3)`; modifies the *calling thread's* signal mask, unlike `sigprocmask(2)` which is process-wide in single-threaded contexts.
- `nix::sys::signal::SigSet::wait()` — wraps `sigwait(3)`; blocks until one of the signals in the set is pending and dequeues it, returning the signal number.
- `nix::sys::signal::SigEvent::new(SigevNotify::SigevSignal { signal: Signal::SIGUSR1, .. })` — targets `SIGUSR1` for timer expiration notification.
- `nix::sys::timer::Timer::new` / `Timer::set` — `timer_create(2)` / `timer_settime(2)` as in `ptmr_sigev_signal`.
- `std::sync::atomic::{AtomicBool, AtomicU32}` — cross-thread expiry counter and stop flag; safe to use outside signal handlers because `sigwait` runs in a normal thread context.

---

### `ptmr_null_evp` — [`src/bin/ptmr_null_evp.rs`](src/bin/ptmr_null_evp.rs)

**TLPI §23.6 / §23.6.3** | C source: [`ptmr_null_evp.c`](https://man7.org/tlpi/code/online/dist/timers/ptmr_null_evp.c.html)

Demonstrates the `SIGEV_NONE` POSIX timer notification mode: the kernel tracks the timer
but delivers no signal and creates no thread on expiration.  The application must poll
`timer_gettime(2)` to detect expiry.

`timer_gettime` returns the remaining time as an `itimerspec`.  When the timer has fired
and not been re-armed, both `it_value` fields are zero.  The nix wrapper models this as
`Option<Expiration>`: `None` indicates the timer has expired; `Some(Expiration::OneShot(ts))`
carries the remaining time.

`SIGEV_NONE` is appropriate when polling overhead is acceptable and the code needs to
avoid signal-handler complexity — for example, checking at natural synchronisation
points in an event loop iteration.

**Crate usage:**
- `nix::sys::signal::SigEvent::new(SigevNotify::SigevNone)` — constructs the `sigevent` with `sigev_notify = SIGEV_NONE`; the kernel will not deliver any notification.
- `nix::sys::timer::Timer::new(ClockId::CLOCK_REALTIME, sigevent)` — `timer_create(2)` with `SIGEV_NONE`.
- `nix::sys::timer::Timer::set(Expiration::OneShot(TimeSpec), TimerSetTimeFlags::empty())` — `timer_settime(2)` with a one-shot 1 s expiry.
- `nix::sys::timer::Timer::get()` — wraps `timer_gettime(2)`; returns `Ok(None)` when `it_value == 0` (timer expired), or `Ok(Some(Expiration::OneShot(ts)))` with the remaining time.

---

### `cpu_burner` — [`src/bin/cpu_burner.rs`](src/bin/cpu_burner.rs)

**TLPI §23** | C source: [`cpu_burner.c`](https://man7.org/tlpi/code/online/dist/timers/cpu_burner.c.html)

A utility program that consumes CPU time in a tight spin loop, useful for testing
timer signal delivery under CPU load (particularly `ITIMER_VIRTUAL` and `ITIMER_PROF`,
which count CPU time rather than wall-clock time).

`alarm(2)` schedules a single `SIGALRM` after N real seconds.  The signal handler sets
an `AtomicBool` stop flag; the burn loop checks the flag on every iteration.  Using
`alarm` as the cap rather than `Instant::now()` avoids the overhead of a `clock_gettime`
syscall on every tight-loop iteration.

`SA_RESTART` is set on the `SIGALRM` handler so that any slow system calls interrupted
by the signal are automatically restarted by the kernel — appropriate here since the
burn loop itself makes no syscalls.

**Crate usage:**
- `nix::unistd::alarm::set(secs: u32) -> Option<u32>` — wraps `alarm(2)`; returns the remaining time of any previously active alarm, allowing the caller to detect and handle a pre-existing alarm.
- `nix::sys::signal::sigaction(Signal::SIGALRM, &SigAction)` — installs the stop-flag handler with `SA_RESTART`.
- `std::sync::atomic::AtomicBool` — the stop flag; atomic load/store are async-signal-safe and avoid any locks in the signal handler.

---

### `cpu_multi_burner` — [`src/bin/cpu_multi_burner.rs`](src/bin/cpu_multi_burner.rs)

**TLPI §23** | C source: [`cpu_multi_burner.c`](https://man7.org/tlpi/code/online/dist/timers/cpu_multi_burner.c.html)

Multi-process variant of `cpu_burner`.  Forks N child processes; each child installs a
`SIGALRM` handler, calls `alarm(secs)`, and spins until the signal fires.  The parent
collects all children with `waitpid(-1, ...)`.

The critical correctness point: after `fork(2)`, the child process has a copy of the
parent's stdio buffers.  Using `std::process::exit()` (which calls `atexit` handlers
and flushes buffers) in the child would cause those buffers to be flushed twice — once
from the child and once from the parent — corrupting output.  The implementation uses
`libc::_exit(0)` in the child to bypass all cleanup, matching the POSIX requirement.

**Crate usage:**
- `nix::unistd::fork()` — wraps `fork(2)`; returns a type-safe `ForkResult` enum (`Parent { child: Pid }` or `Child`), eliminating the raw integer check.
- `nix::unistd::alarm::set(secs)` — per-child alarm, as in `cpu_burner`.
- `nix::sys::wait::waitpid(Pid::from_raw(-1), None)` — `waitpid(-1, ...)`: waits for any child; called in a loop to reap all N children.
- `libc::_exit(0)` / `libc::_exit(1)` — terminates the child immediately without flushing the inherited stdio buffers; the only correct way to exit after `fork` when the parent may have buffered output.

---

### `cpu_multithread_burner` — [`src/bin/cpu_multithread_burner.rs`](src/bin/cpu_multithread_burner.rs)

**TLPI §23** | C source: [`cpu_multithread_burner.c`](https://man7.org/tlpi/code/online/dist/timers/cpu_multithread_burner.c.html)

Thread-based alternative to `cpu_multi_burner`.  Spawns N threads; each burns CPU for
the specified duration.  This avoids `fork`/`waitpid` overhead and keeps all threads in
a shared address space.

Rather than using `alarm(2)` (which delivers `SIGALRM` to one arbitrary thread in the
process, making per-thread timer control unreliable), each thread tracks its own
deadline as `Instant::now() + Duration::from_secs(secs)`.  The `Instant::now()` check
on every iteration adds a `clock_gettime(CLOCK_MONOTONIC)` call — small but measurable
overhead compared to the raw spin in `cpu_burner`.  The shared `Arc<AtomicBool>` stop
flag allows the main thread to cancel all burner threads early.

**Crate usage:**
- `std::thread::spawn` — creates OS threads (maps to `pthread_create` on Linux); each thread has an independent stack and runs on the process's thread pool.
- `std::sync::Arc<AtomicBool>` — shared ownership of the stop flag across threads; `Arc` provides the reference counting, `AtomicBool` provides the lock-free read/write.
- `std::time::Instant` — reads `CLOCK_MONOTONIC` via `clock_gettime(2)`; monotonic so it is unaffected by wall-clock adjustments.
- No signal-related crates are used — this is intentional; signal delivery to multi-threaded programs goes to an arbitrary thread, so `alarm(2)` cannot provide per-thread deadlines.

---

### `timed_read` — [`src/bin/timed_read.rs`](src/bin/timed_read.rs)

**TLPI §23** | C source: [`timed_read.c`](https://man7.org/tlpi/code/online/dist/timers/timed_read.c.html)

Demonstrates `select(2)` with a timeout as the canonical "read with deadline" pattern.
`select(2)` monitors a set of file descriptors and returns when at least one becomes
ready for I/O or when the timeout expires.

The program adds stdin (fd 0) to the read-fd set and passes a `timeval` timeout.
`select` returns:
- `0` — timeout elapsed, no fd became ready.
- `> 0` — one or more fds are ready; stdin has data, which is then read to string.
- `Err` — signal interrupted the call (`EINTR`) or another error.

`select(2)` modifies the `timeval` in place to reflect the remaining time; the
implementation relies on this to print the "timed out" message accurately.

**Limitations:** `select(2)` is restricted to fd numbers below `FD_SETSIZE` (1024 on
Linux).  For higher fd numbers or better scalability use `poll(2)` or `epoll(7)`.

**Crate usage:**
- `nix::sys::select::select(nfds, rfds, wfds, efds, timeout)` — wraps `select(2)`; `nfds` is the highest fd number plus one (here 1, covering only fd 0); returns the number of ready fds.
- `nix::sys::select::FdSet` — a type-safe wrapper around the `fd_set` bitmask; `insert` and `contains` avoid off-by-one errors in the raw C API.
- `nix::sys::time::TimeVal::new(sec, usec)` — constructs the `struct timeval` passed as the timeout; `select` writes the remaining time back into this value before returning.
- `std::os::unix::io::BorrowedFd::borrow_raw(0)` — creates a non-owning `BorrowedFd` for stdin fd 0 without transferring ownership; required by the nix `FdSet::insert` API which expects a `BorrowedFd`.

---

## Clock sources

The binaries use three clock identifiers:

| Clock | Kernel constant | Measures | Wraps |
|---|---|---|---|
| `CLOCK_REALTIME` | `0` | Wall-clock time (UTC); can jump on `settimeofday` | `rustix::time::ClockId::Realtime` / `nix::time::ClockId::CLOCK_REALTIME` |
| `CLOCK_MONOTONIC` | `1` | Monotonically increasing; unaffected by wall-clock changes | `std::time::Instant` internally |
| `CLOCK_PROCESS_CPUTIME_ID` | `2` | CPU time consumed by this process | Available via `rustix::time::clock_gettime` |

---

## Crate selection rationale

| Syscall | Crate | Reason |
|---|---|---|
| `nanosleep(2)` | `libc` | No rustix/nix wrapper exposes the `rem` output argument in the form needed |
| `clock_nanosleep(2)` | `nix` | `nix::time::clock_nanosleep` provides a safe, ergonomic wrapper |
| `clock_gettime(2)` | `rustix` | `rustix::time::clock_gettime` returns `Timespec` directly with no error path |
| `timerfd_create/settime` | `rustix` | Full coverage in `rustix::time` |
| `setitimer(2)` | `libc` | No rustix or nix wrapper for `setitimer`; `itimerval` uses microseconds (`timeval`), not nanoseconds |
| `timer_create/settime/gettime` | `nix` | `nix::sys::timer::Timer` provides RAII + `timer_create`/`timer_settime`/`timer_gettime` |
| `sigaction(2)` | `nix` | `nix::sys::signal::sigaction` with `SaFlags` and `SigAction` |
| `pause(2)` | `nix` | `nix::unistd::pause()` |
| `alarm(2)` | `nix` | `nix::unistd::alarm::set()` — returns previous alarm remaining time |
| `fork(2)` / `waitpid(2)` | `nix` | `nix::unistd::fork`, `nix::sys::wait::waitpid` |
| `pthread_sigmask(3)` / `sigwait(3)` | `nix` | `nix::sys::signal::pthread_sigmask`, `SigSet::wait()` |
| `select(2)` | `nix` | `nix::sys::select::select` with `FdSet` / `TimeVal` |
| `_exit(2)` | `libc` | No nix wrapper; must bypass all Rust/C cleanup in child after `fork` |
