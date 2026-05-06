# signals — Signals (TLPI §20–22)

Signals are the kernel's mechanism for delivering asynchronous notifications to a process.
Every signal has a *disposition*: the kernel can execute a user-installed handler function
(catch), silently discard it (ignore, `SIG_IGN`), or apply the signal's default action
(`SIG_DFL`), which is termination, core dump, stop, or continue depending on the signal.
SIGKILL and SIGSTOP can never be caught or ignored.

The kernel maintains a per-thread *signal mask* — a bitmask of signals currently blocked.
A signal sent to a blocked thread is recorded in the *pending set* (a second bitmask) and
held there until the thread unblocks it.  Standard POSIX signals (numbers 1–31) are
represented in these bitmasks, so a second delivery of an already-pending standard signal is
silently *coalesced* — only one delivery occurs.  POSIX real-time signals (SIGRTMIN through
SIGRTMAX) are *queued* per occurrence in a linked list, bounded by `RLIMIT_SIGPENDING`.

The `sigprocmask(2)` syscall mutates the signal mask using one of three operations:
`SIG_BLOCK` (add signals), `SIG_UNBLOCK` (remove signals), or `SIG_SETMASK` (replace
entirely).  `sigpending(2)` returns the current pending set.  `sigsuspend(2)` atomically
replaces the mask with a caller-supplied one and suspends, solving the unavoidable race
between a separate `sigprocmask` + `pause` pair.

`sigaction(2)` is the POSIX way to install handlers.  It returns the previous disposition,
keeps the handler installed after delivery (unlike the unreliable legacy `signal(2)`), and
accepts flags: `SA_RESTART` to auto-restart interrupted syscalls, `SA_ONSTACK` to run on an
alternate stack, `SA_SIGINFO` to pass extended sender info via `siginfo_t`, and
`SA_RESETHAND` to restore `SIG_DFL` after one delivery.

Signal handlers run on the interrupted thread's stack and may fire at any point in the
program.  The `signal-safety(7)` man page lists the *async-signal-safe* functions — the only
functions that may be called from a handler.  The list includes `write(2)`, `_exit(2)`,
`kill(2)`, `sigprocmask(2)`, and a handful of others, but explicitly excludes `printf`,
`malloc`, `free`, `pthread_mutex_lock`, and anything else that may hold an internal lock.
In Rust, atomic operations (`AtomicBool`, `AtomicU32` with `Ordering::Relaxed`) are also
safe because they compile to lock-free hardware instructions.

TLPI reference: Chapters 20–22 (§20–§22).  
Book: <https://man7.org/tlpi/>  
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Binaries

### `ouch` — [`src/bin/ouch.rs`](src/bin/ouch.rs)
**TLPI §20.3** | C source: [`ouch.c`](https://man7.org/tlpi/code/online/dist/signals/ouch.c.html)

The three signal dispositions in sequence: custom handler, ignore, default.  A
`sigaction(2)` call is made for each disposition on SIGINT, and `raise(3)` self-delivers
the signal to exercise each one.  The default disposition is installed last but SIGINT is
not raised again, because that would terminate the process and suppress the final output.

The signal handler `sigint_handler` uses `libc::write(2)` directly rather than `println!`
because `println!` acquires a mutex on the stdio buffer — calling it from a handler that
fired while the main thread's `println!` was mid-execution would cause a deadlock.
`write(2)` is listed in `signal-safety(7)` as async-signal-safe.

**Key Linux behaviour:** `SIG_IGN` survives across `execve(2)` (the new program inherits
the ignore disposition).  `SIG_DFL` is always restored by `execve` for signals that had a
custom handler — the kernel cannot safely keep a handler function pointer that points into
the replaced address space.

**Crate usage:**
- `nix::sys::signal::sigaction` — wraps `sigaction(2)`; takes a `SigAction` struct
  encapsulating handler, `SA_*` flags, and the signal mask to block during handler execution
- `nix::sys::signal::SigHandler::{Handler, SigIgn, SigDfl}` — typed representation of the
  three kernel dispositions; the kernel stores these as function pointers or sentinel values
  (`SIG_DFL=0`, `SIG_IGN=1`) in the per-process signal disposition table
- `nix::sys::signal::raise` — wraps `raise(3)`, which the C library implements as
  `kill(getpid(), sig)` (or `tgkill(getpid(), gettid(), sig)` on Linux) and delivers the
  signal synchronously to the calling thread before returning
- `libc::write` — direct syscall for async-signal-safe output from within the handler

---

### `intquit` — [`src/bin/intquit.rs`](src/bin/intquit.rs)
**TLPI §20.3** | C source: [`intquit.c`](https://man7.org/tlpi/code/online/dist/signals/intquit.c.html)

Installs separate handlers for SIGINT (Ctrl-C) and SIGQUIT (Ctrl-\\), self-delivers both,
and counts deliveries with per-signal `AtomicU32` counters.  The distinction matters: the
kernel default for SIGQUIT is to terminate the process *and* write a core dump, whereas
SIGINT simply terminates.  Both counters should be 1 after the two `raise` calls.

The handlers use `Ordering::Relaxed` for the atomic increment, which is correct here: the
main thread reads the counters only after `raise` returns, and `raise` delivers signals
synchronously on the same thread, so there is a happens-before edge without needing
acquire/release.

**Crate usage:**
- `nix::sys::signal::SigAction::new` — packs `(handler, flags, blocked-mask)` into the
  struct that maps directly to the kernel's `struct sigaction`
- `nix::sys::signal::SaFlags::empty()` — no `SA_RESTART`, no `SA_SIGINFO`: interrupted
  syscalls return `EINTR`, and the handler receives only the signal number (not `siginfo_t`)
- `nix::sys::signal::raise` — type-safe self-delivery using nix's `Signal` enum; avoids the
  `libc::kill(libc::getpid(), sig_number)` two-call pattern and the integer cast
- `std::sync::atomic::AtomicU32` — lock-free counter that is safe to write from a signal
  handler; compiles to a single `LOCK ADD` instruction on x86-64

---

### `signal` — [`src/bin/signal.rs`](src/bin/signal.rs)
**TLPI §20.13** | C source: [`signal.c`](https://man7.org/tlpi/code/online/dist/signals/signal.c.html)

Side-by-side comparison of `signal(2)` and `sigaction(2)` portability.  On Linux/glibc
`signal()` is implemented via `sigaction` with `SA_RESETHAND | SA_NODEFER`, making it
*one-shot*: the handler is reset to `SIG_DFL` after the first delivery.  On BSD-derived
systems `signal()` keeps the handler installed, making code relying on either behaviour
non-portable.  `sigaction` with `SA_RESTART` is always portable and persistent.

**Crate usage:**
- `nix::sys::signal::signal` — wraps `signal(2)`; returns the previous `SigHandler`; should
  not be used in production code because of its non-portable one-shot semantics on Linux
- `nix::sys::signal::sigaction` with `SaFlags::SA_RESTART` — persistent handler that also
  transparently restarts slow syscalls (`read`, `write`, `accept`, etc.) interrupted by the
  signal; the kernel sets the `SA_RESTART` flag in the sigaction disposition table entry

---

### `signal_functions` — [`src/bin/signal_functions.rs`](src/bin/signal_functions.rs)
**TLPI §20** | C source: [`signal_functions.c`](https://man7.org/tlpi/code/online/dist/signals/signal_functions.c.html)

A reusable `signal_install` helper that wraps `sigaction` with `SA_RESTART`, returning the
previous `SigHandler`.  Delivers SIGUSR1 three times to verify the handler remains installed
across multiple deliveries (confirming `SA_RESTART` does not imply one-shot behaviour).

**Crate usage:**
- `nix::sys::signal::sigaction` — the `old` return value exposes `.handler()` to retrieve
  the previous disposition, allowing callers to save and restore it
- `nix::sys::signal::SaFlags::SA_RESTART` — the flag in the kernel disposition entry that
  causes `ERESTARTSYS` to be converted to a syscall restart rather than returning `EINTR` to
  userspace when the handler returns

---

### `t_kill` — [`src/bin/t_kill.rs`](src/bin/t_kill.rs)
**TLPI §20.5** | C source: [`t_kill.c`](https://man7.org/tlpi/code/online/dist/signals/t_kill.c.html)

Sends an arbitrary signal to a specified PID, demonstrating `kill(2)` permission rules.
`kill(2)` is misnamed: it sends any signal, not just SIGKILL.  The kernel enforces that the
sender's real or effective UID matches the target's real UID or saved set-user-ID, or that
the sender holds `CAP_KILL`.  Special PIDs: 0 means the process's own process group; -1 is
a broadcast to all processes the sender may signal.

**Crate usage:**
- `nix::sys::signal::kill(Pid, Signal)` — type-safe wrapper around `kill(2)`; accepts the
  typed `Pid` newtype and the `Signal` enum, preventing mixing raw integers
- `nix::unistd::Pid::from_raw(i32)` — constructs a typed PID from a raw integer; the newtype
  prevents accidental confusion with other integer arguments
- `nix::sys::signal::Signal::try_from(i32)` — validates the integer against the known signal
  table; signals outside 1–SIGRTMAX return an error

---

### `sig_sender` — [`src/bin/sig_sender.rs`](src/bin/sig_sender.rs)
**TLPI §20.5** | C source: [`sig_sender.c`](https://man7.org/tlpi/code/online/dist/signals/sig_sender.c.html)

Sends `num-sigs` copies of a chosen signal to a target PID as fast as possible, then sends
SIGTERM to indicate completion.  Intended to be paired with `sig_receiver` to measure
signal delivery, coalescing, and the effect of the pending set bitmask.  Because standard
signals coalesce, the receiver may see far fewer than `num-sigs` deliveries.

**Crate usage:**
- `nix::sys::signal::kill` — loop body; each call is a syscall that delivers one signal
  token into the target's pending set (or, if the signal is unblocked, fires the handler
  immediately)

**Tests:** `test_send_signals_delivers_to_self` uses `signal_hook::low_level::register` to
install an atomic-flag handler for SIGUSR1 and SIGTERM, verifying that one delivery reaches
the handler.  `serial_test::serial` prevents concurrent test signal interference.

---

### `sig_receiver` — [`src/bin/sig_receiver.rs`](src/bin/sig_receiver.rs)
**TLPI §20.9** | C source: [`sig_receiver.c`](https://man7.org/tlpi/code/online/dist/signals/sig_receiver.c.html)

Counts SIGUSR1 deliveries and exits on SIGTERM, demonstrating two blocking strategies:

- **Timed wait** (`sleep_secs > 0`): `std::thread::sleep` blocks until the duration
  expires; SIGUSR1 can interrupt the underlying `nanosleep(2)` syscall, but the count is
  updated atomically by the handler regardless of interrupt timing.
- **Event loop** (`sleep_secs == 0`): `pause(2)` suspends the process until any signal
  arrives (always returns with `EINTR`); the loop re-checks `GOT_TERM` after each wakeup
  because SIGUSR1 deliveries also break out of `pause`.

**Crate usage:**
- `nix::unistd::pause` — wraps `pause(2)`, which is defined in POSIX as: "suspend the
  calling thread until delivery of any unblocked signal" and always returns -1/EINTR
- `nix::sys::signal::sigaction` with `SaFlags::empty()` — SIGUSR1 handler does not need
  `SA_RESTART` because `pause` unconditionally returns on interruption

---

### `t_sigsuspend` — [`src/bin/t_sigsuspend.rs`](src/bin/t_sigsuspend.rs)
**TLPI §22.9** | C source: [`t_sigsuspend.c`](https://man7.org/tlpi/code/online/dist/signals/t_sigsuspend.c.html)

Demonstrates the race condition in the naive `sigprocmask` + `pause` idiom and shows how
`sigsuspend(2)` eliminates it.  The naive approach:

```
sigprocmask(SIG_UNBLOCK, &mask, NULL);   // <- signal can arrive here
pause();                                  // <- missed! pause never wakes
```

`sigsuspend` makes the unblock and suspend a single atomic kernel operation.  Steps:
1. Install SIGUSR1 handler.
2. `sigprocmask(SIG_BLOCK)` — SIGUSR1 goes to pending set on self-send.
3. `kill(Pid::this(), SIGUSR1)` — signal queued in pending set.
4. `SigSet::empty().suspend()` — kernel atomically unblocks SIGUSR1 and suspends; the
   pending signal fires the handler immediately; `sigsuspend` returns EINTR.
5. `sigprocmask(SIG_SETMASK, &old_mask)` — restore original mask.

**Crate usage:**
- `nix::sys::signal::sigprocmask(SigmaskHow, Option<&SigSet>, Option<&mut SigSet>)` —
  wraps `sigprocmask(2)`; the three `SigmaskHow` variants correspond to `SIG_BLOCK`,
  `SIG_UNBLOCK`, `SIG_SETMASK`; the optional old-mask output parameter captures the current
  mask before modification
- `nix::sys::signal::SigSet::suspend()` — wraps `sigsuspend(2)`; installs the given set as
  the new mask atomically with the suspend; returns `Ok(())` when the errno is `EINTR`
  (which is always the case on return)
- `nix::sys::signal::kill(Pid::this(), Signal)` — `Pid::this()` calls `getpid(2)` to
  obtain the current PID without a separate syscall

---

### `signalfd_sigval` — [`src/bin/signalfd_sigval.rs`](src/bin/signalfd_sigval.rs)
**TLPI §22.11** | C source: [`signalfd_sigval.c`](https://man7.org/tlpi/code/online/dist/signals/signalfd_sigval.c.html)

Creates a `signalfd(2)` file descriptor that delivers SIGUSR1 as readable data rather than
via a handler.  This is the Linux-specific alternative to signal handlers: instead of
async handler invocation, the process calls `read(2)` on the fd to receive a
`signalfd_siginfo` struct containing the signal number, sender PID, UID, and (for RT
signals) the `si_value` payload.  Because delivery is synchronous with `read`, there is no
async-signal-safe restriction on what code processes the signal.

The signal *must* be blocked via `sigprocmask` before creating the signalfd.  The correct
ordering is: block first, then `signalfd` — if a signal arrives between `signalfd` and
`sigprocmask`, the default action fires and the signal is lost.

`signalfd` integrates naturally with `epoll`/`poll`: the fd becomes readable when a
matching signal is pending, enabling I/O-multiplexed event loops that handle both network
events and signals in the same thread without threads or async handlers.

**Crate usage:**
- `nix::sys::signalfd::SignalFd::with_flags(&SigSet, SfdFlags)` — wraps `signalfd(2)`;
  creates the fd listening for all signals in the given set; returns `ENODEV` on kernels
  without `CONFIG_SIGNALFD` (uncommon post-3.x)
- `nix::sys::signalfd::SfdFlags::SFD_CLOEXEC` — sets `O_CLOEXEC` on the fd atomically at
  creation, preventing leakage into child processes without a separate `fcntl`
- `nix::sys::signalfd::SignalFd::read_signal()` — wraps `read(2)` on the fd; returns
  `Option<signalfd_siginfo>` (None if the read would block with `SFD_NONBLOCK`)
- `nix::sys::signal::sigprocmask` / `nix::sys::signal::SigmaskHow::SIG_BLOCK` — blocks
  the signal set so the kernel routes it to the pending queue rather than dispatching it

---

### `catch_rtsigs` — [`src/bin/catch_rtsigs.rs`](src/bin/catch_rtsigs.rs)
**TLPI §22.8** | C source: [`catch_rtsigs.c`](https://man7.org/tlpi/code/online/dist/signals/catch_rtsigs.c.html)

Proves RT signal queueing semantics by self-sending `SIGRTMIN` and `SIGRTMIN+1` three times
each while they are blocked, then observing all six deliveries.  If these were standard
signals (e.g. SIGUSR1), the three sends would coalesce into a single pending bit and only
one delivery would occur.

`nix::Signal` is an enum of compile-time-known signal numbers (1–31 plus a few aliases)
and cannot represent `SIGRTMIN()` because RT signal numbers are allocated dynamically by
glibc's thread library (NPTL uses `SIGRTMIN` and `SIGRTMIN+1` internally, so the first
application-visible RT signal is actually `SIGRTMIN()` at runtime, which is `SIGRTMIN+2`
on many systems).  The binary therefore uses `libc::sigaction` and `libc::kill` directly.

**Key Linux kernel behaviour:** RT signals are queued in a `sigqueue` linked list per
thread.  Each `kill(2)` or `sigqueue(3)` call for an RT signal allocates a node in that
list (subject to `RLIMIT_SIGPENDING`), so N sends produce exactly N deliveries.  Delivery
order within a signal number is FIFO; across different RT signals, the kernel delivers
lower-numbered signals first.

**Crate usage (raw libc — bypassed nix entirely):**
- `libc::SIGRTMIN()` — a function call (not a constant) that returns the lowest RT signal
  number available to the application; `nix::Signal` has no variant for dynamic numbers
- `libc::sigaction` / `libc::sigemptyset` — used directly because nix cannot construct a
  `SigAction` for a dynamic signal number
- `libc::kill(libc::getpid(), sig)` — raw kill(2) with raw integer signal number; nix's
  typed `kill` cannot accept values outside the `Signal` enum

---

### `sig_speed_sigsuspend` — [`src/bin/sig_speed_sigsuspend.rs`](src/bin/sig_speed_sigsuspend.rs)
**TLPI §20.14** | C source: [`sig_speed_sigsuspend.c`](https://man7.org/tlpi/code/online/dist/signals/sig_speed_sigsuspend.c.html)

Round-trip signal latency benchmark.  Forks a parent and child; they ping-pong SIGUSR1
(parent→child) and SIGUSR2 (child→parent) for `num-sigs` iterations using `sigsuspend` for
synchronised waiting.  Measures total wall time and reports throughput in signals/second.

The `sigsuspend_for(signal)` helper builds a mask containing *all* signals except the
one being waited for (`SigSet::all()` then `remove(signal)`), so the suspend unblocks only
the expected signal and re-blocks it implicitly when the handler returns.

**Crate usage:**
- `nix::unistd::fork()` — wraps `fork(2)`; returns `ForkResult::Parent { child }` or
  `ForkResult::Child`; the `unsafe` block is required because post-fork the child is in
  an async-signal-safe context (only one thread, but stdio buffers are duplicated)
- `nix::sys::wait::waitpid` — parent calls `waitpid(2)` to reap the child and avoid a
  zombie process; called after the ping-pong loop so it doesn't block prematurely
- `nix::sys::signal::SigSet::all()` — creates the full signal set; combined with
  `remove(signal)` to build the suspend mask that unblocks exactly one signal
- `nix::sys::signal::SigSet::suspend()` — atomic `sigsuspend(2)` as described in `t_sigsuspend`
- `libc::_exit(0)` in the child — `_exit` skips stdio flushing and `atexit` handlers,
  which is mandatory after `fork` + `exec`-less child to avoid double-flushing buffered
  output from the parent

---

### `t_sigqueue` — [`src/bin/t_sigqueue.rs`](src/bin/t_sigqueue.rs)
**TLPI §22.8** | C source: [`t_sigqueue.c`](https://man7.org/tlpi/code/online/dist/signals/t_sigqueue.c.html)

Sends a signal with an integer payload via `sigqueue(3)`.  Neither rustix nor nix 0.29
wraps `sigqueue(3)` or the underlying `rt_sigqueueinfo(2)` syscall, so this binary calls
`libc::syscall(SYS_rt_sigqueueinfo)` directly with a manually constructed `siginfo_t`.

The `sival_int` field of the `si_value` union sits at byte offset 20 within `siginfo_t` on
Linux x86-64 (layout: `si_signo[4] + si_errno[4] + si_code[4] + si_pid[4] + si_uid[4]`
then the union at +20).  Because the libc crate's `siginfo_t` does not expose `sival_int`
directly on Linux (it exposes only `sival_ptr`), the code writes the value with
`std::ptr::write_unaligned` at the computed byte offset.  The `si_code` must be set to
`SI_QUEUE` to indicate a `sigqueue`-originated delivery; `sigwaitinfo` and `SA_SIGINFO`
handlers check this field to know whether `si_value` is meaningful.

**Crate usage:**
- `libc::syscall(libc::SYS_rt_sigqueueinfo, pid, sig, &siginfo_t)` — raw syscall because
  no safe Rust wrapper exists; `rt_sigqueueinfo(2)` is the kernel entry point for
  `sigqueue(3)` and for RT signal data delivery
- `std::ptr::write_unaligned` — writes `sival_int` at computed byte offset 20 without
  creating a reference to `siginfo_t`'s interior, avoiding undefined behaviour from
  potential misalignment

---

### `t_sigwaitinfo` — [`src/bin/t_sigwaitinfo.rs`](src/bin/t_sigwaitinfo.rs)
**TLPI §22.10** | C source: [`t_sigwaitinfo.c`](https://man7.org/tlpi/code/online/dist/signals/t_sigwaitinfo.c.html)

Demonstrates `sigwaitinfo(2)`, the synchronous signal consumption API.  Unlike a handler
(which runs asynchronously and interrupts the main thread), `sigwaitinfo` *is* the blocking
call: it removes a signal from the pending set and returns its `siginfo_t` with full
metadata — sender PID, UID, and `si_value`.

`sigwaitinfo` is absent from nix 0.29, so the binary uses raw libc.  The signal must be
blocked before the self-send so it accumulates in the pending set rather than triggering
the default action.  `sigwaitinfo` returns -1 and sets `errno = EINTR` if interrupted by a
signal not in the wait set (uncommon in single-threaded programs but possible).

**Crate usage (raw libc):**
- `libc::sigprocmask(SIG_BLOCK, &mask, null_mut())` — block SIGUSR1 before the self-send
- `libc::sigwaitinfo(&mask, &mut info)` — synchronously dequeues the pending signal; the
  `info.si_pid()` field identifies the sender; not in nix 0.29
- `nix::sys::signal::raise` — used for the self-send because it is available in nix and
  type-safe; mixing nix and libc is intentional here to minimise raw-libc surface

---

### `t_sigaltstack` — [`src/bin/t_sigaltstack.rs`](src/bin/t_sigaltstack.rs)
**TLPI §21.3** | C source: [`t_sigaltstack.c`](https://man7.org/tlpi/code/online/dist/signals/t_sigaltstack.c.html)

Allocates an alternate signal stack in a heap `Vec`, installs it with `sigaltstack(2)`, and
installs a SIGUSR1 handler with `SA_ONSTACK`.  The handler reads the hardware stack pointer
via inline assembly to confirm it is running within the alternate stack's address range.

An alternate stack is critical when the default signal disposition is SIGSEGV or SIGBUS: if
the main stack has overflowed (causing SIGSEGV), the signal handler cannot safely execute
on the already-exhausted stack.  `sigaltstack` provides a separate emergency stack.

`sigaltstack(2)` has no wrapper in either nix 0.29 or rustix, so `libc::sigaltstack` is
used as an escape hatch.

**Crate usage:**
- `libc::sigaltstack(&stack_t, null_mut())` — installs the alternate stack; `ss_flags=0`
  means activate; `SS_DISABLE` would remove it; no nix/rustix wrapper available
- `nix::sys::signal::SaFlags::SA_ONSTACK` — tells the kernel to switch to the registered
  alternate stack before running this handler; without this flag the handler runs on
  whichever stack was active at signal delivery
- Inline `asm!("mov {}, rsp")` — reads the `rsp` register to verify the handler's stack
  pointer falls within the alternate stack's address range

---

### `siginterrupt` — [`src/bin/siginterrupt.rs`](src/bin/siginterrupt.rs)
**TLPI §21.5** | C source: [`siginterrupt.c`](https://man7.org/tlpi/code/online/dist/signals/siginterrupt.c.html)

Contrasts the behaviour of a blocking `read(2)` on a pipe when a SIGALRM fires, with and
without `SA_RESTART`.

- **Without `SA_RESTART`**: the kernel delivers the signal, runs the handler, and upon
  handler return converts `ERESTARTSYS` to `EINTR` and returns from `read`.  The program
  sees `Err(EINTR)`.
- **With `SA_RESTART`**: upon handler return, the kernel converts `ERESTARTSYS` back into
  a restarted `read` syscall.  The read blocks again until the write end of the pipe is
  closed (when the variable holding `write_fd` is dropped), at which point `read` returns 0
  (EOF).

The write end of the pipe must be held open while `read` is blocking; closing it before the
`alarm` fires would produce immediate EOF rather than a genuine EINTR/restart test.

**Crate usage:**
- `nix::unistd::alarm::set(secs: u32) -> Option<u32>` — wraps `alarm(2)`; returns the
  remaining time of any previously scheduled alarm; preferred over `libc::alarm` because
  it returns `Option<u32>` (None when no previous alarm was set) instead of returning 0
  ambiguously
- `nix::unistd::pipe()` — wraps `pipe2(2)` (or `pipe(2)`) and returns typed `OwnedFd`
  handles; ownership drop automatically calls `close(2)`
- `nix::unistd::read(fd, &mut buf)` — wraps `read(2)`; returns `Err(Errno::EINTR)` when
  interrupted without `SA_RESTART`, or returns 0 on EOF after an implicit restart

---

### `sigmask_longjmp` — [`src/bin/sigmask_longjmp.rs`](src/bin/sigmask_longjmp.rs)
**TLPI §21.2** | C source: [`sigmask_longjmp.c`](https://man7.org/tlpi/code/online/dist/signals/sigmask_longjmp.c.html)

Rust has no `setjmp`/`longjmp` equivalent in safe code.  This binary emulates the
semantics of `sigsetjmp(buf, 1)` + `siglongjmp` — the C functions that save and restore
the signal mask on non-local jump — using explicit `sigprocmask` save/restore calls.

In C, plain `setjmp`/`longjmp` does NOT restore the signal mask (the mask after longjmp
reflects whatever it was at the jump point, not the saved state).  `sigsetjmp` with
`savesigs=1` saves the mask in the jump buffer and restores it on `siglongjmp`.  The Rust
idiom achieves the same guarantee with a saved `SigSet` variable.

**Crate usage:**
- `nix::sys::signal::sigprocmask(SIG_BLOCK, None, Some(&mut saved))` — query-only
  invocation: passing `None` as the new mask reads the current mask without modifying it
- `nix::sys::signal::SigmaskHow::SIG_SETMASK` — restores the exact saved set, equivalent
  to `siglongjmp`'s mask restoration
- `nix::sys::signal::SigSet::contains(Signal)` — queries whether a signal is present in
  the set, used to verify the mask was correctly restored

---

### `ignore_pending_sig` — [`src/bin/ignore_pending_sig.rs`](src/bin/ignore_pending_sig.rs)
**TLPI §20.11** | C source: [`ignore_pending_sig.c`](https://man7.org/tlpi/code/online/dist/signals/ignore_pending_sig.c.html)

Shows that a pending signal is silently discarded when its disposition is changed to
`SIG_IGN` before it is unblocked.  Steps:
1. Install a custom SIGUSR1 handler.
2. Block SIGUSR1 (`sigprocmask SIG_BLOCK`) — it will accumulate in the pending set.
3. Self-send SIGUSR1 (`kill(Pid::this(), SIGUSR1)`) — the signal is now pending.
4. Change disposition to `SIG_IGN` while the signal is still blocked.
5. Unblock SIGUSR1 (`sigprocmask SIG_UNBLOCK`) — the pending signal is discarded.
   The handler from step 1 is never called.

This behaviour is specified by POSIX: a process may change the disposition of a pending
signal at any time; if the disposition is `SIG_IGN` at unblock time, the pending signal
is dropped from the kernel's pending set.

**Crate usage:**
- `nix::sys::signal::sigprocmask` / `SigmaskHow::{SIG_BLOCK, SIG_UNBLOCK}` — block to
  queue the signal, then unblock to trigger the pending-discard
- `nix::sys::signal::SigAction` with `SigHandler::SigIgn` — changes the disposition while
  the signal remains in the pending set

---

### `nonreentrant` — [`src/bin/nonreentrant.rs`](src/bin/nonreentrant.rs)
**TLPI §21.1** | C source: [`nonreentrant.c`](https://man7.org/tlpi/code/online/dist/signals/nonreentrant.c.html)

Demonstrates the reentrancy hazard when a signal handler and the main thread share a global
buffer without synchronisation.  The program fills a `static mut [u8; 64]` with `'M'`, then
`raise(SIGUSR1)` — the handler immediately overwrites it with `'H'`.  Since both operations
are on the same thread and `raise` is synchronous, the handler always runs between the fill
and the read.  In a multi-threaded or preemptible scenario (e.g. the handler fires mid-fill
in the main thread) the buffer would contain a mix of `'M'` and `'H'`.

**Rust 2024 note:** The Rust 2024 edition makes taking a `&mut` reference to a `static mut`
variable a hard error (`static_mut_refs`).  The code uses `std::ptr::addr_of_mut!` and
`std::ptr::write_bytes` to write the buffer, and `std::ptr::read` and `addr_of!` to read
it, avoiding any reference to the static entirely.  Production code should use a
`Mutex<[u8; 64]>` instead.

**Async-signal-safety:** `std::ptr::write_bytes` compiles to `memset`; `memset` is listed
as async-signal-safe on Linux.  Atomic stores via `AtomicBool::store(Ordering::Relaxed)`
compile to a plain `MOV` on x86-64 and are unconditionally safe in handlers.

**Crate usage:**
- `nix::sys::signal::raise(SIGUSR1)` — synchronous self-delivery that fires the handler
  before returning, making the reentrancy visible deterministically in this single-threaded demo
- `std::ptr::write_bytes` / `std::ptr::read` — raw memory operations required by Rust 2024
  `static_mut_refs` restrictions; avoid creating any reference to the `static mut`

---

### `demo_SIGFPE` — [`src/bin/demo_SIGFPE.rs`](src/bin/demo_SIGFPE.rs)
**TLPI §20.3** | C source: [`demo_SIGFPE.c`](https://man7.org/tlpi/code/online/dist/signals/demo_SIGFPE.c.html)

Installs a SIGFPE handler and raises the signal.  The handler exits via `libc::_exit(0)`
rather than returning.  This is mandatory: SIGFPE is a synchronous hardware exception
signal — if the handler returns, the kernel re-delivers the same signal to the same
instruction, creating an infinite loop.  The same constraint applies to SIGSEGV, SIGILL,
and SIGBUS when they arise from hardware faults.

When SIGFPE is sent via `raise` (rather than a real divide-by-zero), returning from the
handler would not cause infinite re-delivery, but the same `_exit` pattern is used to
demonstrate the production-safe idiom.

**Crate usage:**
- `nix::sys::signal::raise(Signal::SIGFPE)` — self-delivers SIGFPE; handler fires before
  `raise` returns (synchronous delivery on the calling thread)
- `libc::write(STDOUT_FILENO, ...)` — async-signal-safe output; `println!` is forbidden in
  signal handlers because it uses a mutex-protected buffer
- `libc::_exit(0)` — async-signal-safe exit that skips `atexit` callbacks and stdio
  flushing; the only correct way to exit from a SIGFPE handler

---

## Async-signal-safety reference

The fundamental constraint for all signal handlers in this crate:

| Safe in handler | Not safe in handler |
|---|---|
| `write(2)` (raw syscall) | `println!` / `eprintln!` (holds stdio mutex) |
| `libc::_exit(2)` | `std::process::exit` (runs atexit/dtors) |
| Atomic ops (`Ordering::Relaxed`) | `Mutex::lock` / `RwLock::write` |
| `kill(2)`, `raise(3)` | `Box::new` / `Vec::push` (calls `malloc`) |
| `ptr::write_bytes` / `ptr::write_volatile` | Any function that may call `malloc` |
| `sigprocmask(2)` | `std::thread::spawn` |

The `signal-safety(7)` man page is the authoritative reference:
<https://man7.org/linux/man-pages/man7/signal-safety.7.html>

---

## Crate selection rationale

| Syscall / API | Crate used | Reason |
|---|---|---|
| `sigaction(2)`, `sigprocmask(2)`, `kill(2)`, `raise(3)`, `pause(2)`, `alarm(2)`, `fork(2)`, `waitpid(2)`, `pipe(2)`, `read(2)`, `signalfd(2)` | `nix` | nix 0.29 wraps all of these with typed APIs |
| `sigsuspend(2)` | `nix` (`SigSet::suspend`) | Available as a method on `SigSet` |
| `sigwaitinfo(2)` | `libc` (raw) | Absent from nix 0.29 |
| `sigaltstack(2)` | `libc` (raw) | Absent from nix 0.29 and rustix |
| `sigqueue(3)` / `rt_sigqueueinfo(2)` | `libc::syscall` (raw) | Absent from nix 0.29 and rustix |
| RT signal numbers (`SIGRTMIN()`) | `libc` (raw) | Dynamic at runtime; cannot be represented in `nix::Signal` enum |
