# pgsjc — Process Groups, Sessions, and Job Control (TLPI §34)

This crate ports the process-groups, sessions, and job-control examples from
*The Linux Programming Interface* (Kerrisk, 2010), Chapter 34, to Rust.

**Topics covered:** process group creation (`setpgid`/`getpgrp`), session
creation (`setsid`), controlling terminal acquisition and loss, foreground and
background process groups, `SIGHUP` delivery on terminal close and session-leader
exit, `SIGCONT`/`SIGSTOP` interaction with job control, the correct
`SIGTSTP`-handler pattern, and the orphaned-process-group rules that trigger
automatic `SIGHUP` + `SIGCONT` delivery.

**TLPI reference:** Chapter 34 (§34).  
**C source listings:** <https://man7.org/tlpi/code/online/all_files_by_chapter.html>  
**Book home page:** <https://man7.org/tlpi/>

---

## Background: process groups, sessions, and job control

### Process groups

Every process belongs to exactly one *process group*, identified by a
*process group ID* (PGID). A process group has a *leader* whose PID equals the
PGID. `setpgid(pid, pgid)` moves a process to an existing group or creates a new
one. The shell places all processes in a pipeline into the same process group so
that a single `kill(-pgid, sig)` (or a terminal keystroke) reaches every stage
simultaneously.

### Sessions

A *session* is a collection of process groups. A session has a *session leader*
whose SID equals its PID. `setsid(2)` creates a new session, but only if the
caller is not already a process group leader (because that would ambiguously
reuse a PID as both PGID and SID). After `setsid`, the caller's PID, PGID, and
SID are all the same, and the new session has no controlling terminal.

### Controlling terminal

A session may have at most one *controlling terminal*. The terminal is acquired
when a session leader opens a terminal device for the first time (unless
`O_NOCTTY` is specified). One process group within the session is designated the
*foreground process group* (`tcsetpgrp`); all others are *background* groups.

### Signal delivery rules

| Event | Signal | Recipients |
|---|---|---|
| Terminal keystroke (Ctrl-C, Ctrl-\\) | `SIGINT`, `SIGQUIT` | Foreground process group |
| Terminal keystroke Ctrl-Z | `SIGTSTP` | Foreground process group |
| Terminal closed / session leader exits | `SIGHUP` | Foreground process group |
| Orphaned stopped group | `SIGHUP` + `SIGCONT` | Entire orphaned group |
| Background process attempts terminal read | `SIGTTIN` | Background process group |
| Background process attempts terminal write (if `TOSTOP` set) | `SIGTTOU` | Background process group |

### Orphaned process groups

A process group is *orphaned* when no member has a parent in a different process
group within the same session. The kernel detects the orphaning transition: if
any member of the newly orphaned group is *stopped*, the kernel sends `SIGHUP`
followed by `SIGCONT` to every member of the group to prevent those processes
from being silently stranded.

---

## Binaries

### `t_setsid` — [`src/bin/t_setsid.rs`](src/bin/t_setsid.rs)

**TLPI §34.2** | C source: [`t_setsid.c`](https://man7.org/tlpi/code/online/dist/pgsjc/t_setsid.c.html)

Demonstrates `setsid(2)`: the creation of a new session and the loss of the
controlling terminal.

**What it shows:**

`setsid(2)` fails with `EPERM` if the calling process is already a process group
leader, because a process group leader's PID already identifies an existing group
and cannot simultaneously become a new SID. The program forks first; the child's
PID differs from its inherited PGID (the parent's PID), so the child is not a
group leader and the `setsid` call succeeds.

After `setsid` returns:
- `PID == PGID == SID` — the process is the sole member of a brand-new session
  and a brand-new process group.
- The new session has no controlling terminal. Attempting to open `/dev/tty`
  (the alias for the process's controlling terminal) returns `ENXIO`.

This fork-then-setsid sequence is step one of the standard Unix daemonisation
recipe (TLPI §37.2).

**Crate usage:**

- `nix::unistd::fork` — wraps `fork(2)`; returns a typed `ForkResult` enum
  (`Parent { child: Pid }` or `Child`) instead of an `i32` return code.
- `nix::unistd::setsid` — wraps `setsid(2)`; returns the new SID as a typed `Pid`.
- `nix::unistd::getpid`, `getpgrp`, `getsid` — read the caller's PID, PGID, and
  session ID. `getsid(None)` passes `pid=0` to the kernel, meaning "this process".
- `rustix::fs::open` with `OFlags::RDWR` — wraps `open(2)` for `/dev/tty`; the
  `Err` result with `ENXIO` confirms the session has no controlling terminal.
- `libc::_exit` — calls `_exit(2)` directly in the parent after `fork`. Unlike
  `exit(3)`, `_exit` does not flush stdio buffers or run `atexit` handlers, which
  avoids double-flushing output that the parent inherited from the shell.

---

### `catch_SIGHUP` — [`src/bin/catch_SIGHUP.rs`](src/bin/catch_SIGHUP.rs)

**TLPI §34.3** | C source: [`catch_SIGHUP.c`](https://man7.org/tlpi/code/online/dist/pgsjc/catch_SIGHUP.c.html)

Demonstrates that `SIGHUP` is delivered only to the *foreground* process group
when the controlling terminal is closed, not to background groups.

**What it shows:**

Parent and child both install a `SIGHUP` handler and call `pause(2)`. If a
command-line argument is supplied, the child calls `setpgid(0, 0)` to move itself
into a new process group with its own PID as the PGID. The child is then a
*background* process group. When the terminal is closed (e.g., by closing the
terminal emulator window), the kernel sends `SIGHUP` to the foreground process
group only. The child in its own group will not receive it, illustrating the
boundary that `setpgid` creates.

Each process prints its PID, PPID, PGID, and SID before waiting. `alarm(60)`
acts as a fallback so processes exit cleanly even if no `SIGHUP` arrives.

**Crate usage:**

- `nix::sys::signal::sigaction` — installs a `SIGHUP` handler using a typed
  `SigAction` struct. The `extern "C" fn handler` is passed as
  `SigHandler::Handler(handler)`. Using an actual handler (rather than `SIG_IGN`)
  allows the signal to be caught and logged while still preventing the default
  termination action.
- `nix::unistd::setpgid(Pid::from_raw(0), Pid::from_raw(0))` — moves the calling
  process into a new process group. `pid=0` means "this process"; `pgid=0` means
  "use my own PID as the new PGID". This is the call that decouples the child from
  the parent's (foreground) group.
- `nix::unistd::pause` — wraps `pause(2)`; blocks until any signal is delivered,
  always returning `EINTR`.
- `nix::unistd::alarm::set(60)` — wraps `alarm(2)`; schedules a `SIGALRM` after
  60 seconds as a self-destruct timer.
- `nix::unistd::getsid(None)` — reads the session ID (`getsid(0)`).

---

### `disc_SIGHUP` — [`src/bin/disc_SIGHUP.rs`](src/bin/disc_SIGHUP.rs)

**TLPI §34.4** | C source: [`disc_SIGHUP.c`](https://man7.org/tlpi/code/online/dist/pgsjc/disc_SIGHUP.c.html)

Demonstrates `SIGHUP` delivery when the **foreground process group leader** (the
session leader) exits — the scenario you get when a process is made the session
leader by running it with `exec` in a shell.

**What it shows:**

The program forks one child per command-line argument. A child given the argument
`d` ("different group") calls `setpgid(0, 0)` to move into a new process group and
will *not* receive `SIGHUP`. A child given `s` ("same group") stays in the parent's
group and *will* receive `SIGHUP` when the parent (session leader) exits.

Before forking, the program queries the terminal's foreground process group with
`tcgetpgrp`. This confirms which group is currently in the foreground. After all
children are launched, the parent exits (after a 60-second alarm), triggering
`SIGHUP` delivery to the foreground group members.

The recommended invocation is `exec disc_SIGHUP > sig.log 2>&1` inside a shell,
which replaces the shell with this program and makes it the session leader.

**Crate usage:**

- `rustix::termios::tcgetpgrp(stdin())` — wraps `tcgetpgrp(2)`, returning the
  PGID of the terminal's current foreground process group. Returns a typed
  `nix::unistd::Pid`; `.as_raw_nonzero()` extracts the underlying integer for
  display.
- `rustix::stdio::stdin` — returns a `BorrowedFd` for file descriptor 0, used to
  query the controlling terminal's foreground group.
- `nix::unistd::fork`, `setpgid`, `alarm::set`, `pause` — same role as
  `catch_SIGHUP` above.
- `nix::sys::signal::sigaction` — installs `SIGHUP` handler per child. Children
  break out of the fork loop after installing their own handler; this is the same
  pattern as the C version's `for` loop with a `break` in the child branch.

---

### `job_mon` — [`src/bin/job_mon.rs`](src/bin/job_mon.rs)

**TLPI §34.5** | C source: [`job_mon.c`](https://man7.org/tlpi/code/online/dist/pgsjc/job_mon.c.html)

Monitors job-control signal delivery across a multi-stage pipeline, showing that
all stages share a single process group and all receive `SIGINT`/`SIGTSTP`
simultaneously.

**What it shows:**

When a shell runs `job_mon | job_mon | job_mon`, all three processes are placed in
the same process group before any is exec'd. Pressing Ctrl-Z sends `SIGTSTP` to
the entire group at once; pressing Ctrl-C sends `SIGINT`. `SIGCONT` arrives when
the user resumes the job with `fg` or `bg`.

The program uses a simple binary protocol — a 4-byte native-endian `i32` written
to stdout and read from stdin — to pass a monotonically increasing command number
down the pipeline. The first stage (whose stdin is the terminal, detected with
`isatty`) seeds the counter at 0; each subsequent stage increments and forwards it.
The command number is stored in a process-global `AtomicI32` so the signal handler
can read it without a lock.

The `SIGTSTP` handler re-raises `SIGSTOP` (which cannot be caught or ignored, only
`SIGTSTP` can) to actually suspend the process after logging the signal receipt.

**Crate usage:**

- `std::sync::atomic::AtomicI32` — lock-free storage for the per-process command
  number read by the signal handler. Uses `Ordering::Relaxed` since the only
  write occurs before signal handlers are active.
- `rustix::termios::isatty` — wraps `isatty(3)`, used to detect whether stdin or
  stdout is connected to a terminal (first vs. last pipeline stage).
- `rustix::termios::tcgetpgrp(stderr())` — inside the signal handler, queries the
  current foreground process group so the handler can log which group is in the
  foreground at the time the signal arrives.
- `nix::sys::signal::raise(Signal::SIGSTOP)` — sends `SIGSTOP` (uncatchable) to
  the calling process to actually suspend it after the `SIGTSTP` handler runs.
  `SIGTSTP` itself can be caught, so the handler must re-raise the uncatchable
  `SIGSTOP` to honour the suspension semantics.
- `SaFlags::SA_RESTART` — instructs the kernel to automatically restart interrupted
  system calls after the signal handler returns, preventing spurious `EINTR` errors
  in the `pause` loop.
- `nix::sys::signal::sigaction` — installs handlers for `SIGINT`, `SIGTSTP`, and
  `SIGCONT`. All three are caught by the same handler, which logs the signal number
  and process metadata.
- `std::io::Read::read_exact` / `std::io::Write::write_all` — binary pipe I/O for
  the 4-byte counter protocol.

---

### `handling_SIGTSTP` — [`src/bin/handling_SIGTSTP.rs`](src/bin/handling_SIGTSTP.rs)

**TLPI §34.6** | C source: [`handling_SIGTSTP.c`](https://man7.org/tlpi/code/online/dist/pgsjc/handling_SIGTSTP.c.html)

Demonstrates the correct, portable pattern for handling `SIGTSTP` in a
job-control-aware application without breaking shell `fg`/`bg` semantics.

**What it shows:**

Simply catching `SIGTSTP` and returning from the handler does not suspend the
process; the suspension only occurs if the process actually receives and acts on a
`SIGSTOP`-equivalent event. The canonical four-step pattern is:

1. **Reset `SIGTSTP` to `SIG_DFL`** so the signal's default action (suspend) will
   be honoured after unblocking.
2. **`raise(SIGTSTP)`** to re-generate the signal. While the handler is running,
   `SIGTSTP` is blocked by the kernel's default signal-mask-during-handler
   mechanism, so the raised signal stays pending.
3. **Unblock `SIGTSTP`** with `sigprocmask(SIG_UNBLOCK, ...)`. The pending signal
   is now delivered with disposition `SIG_DFL`, which stops the process.
4. **Execution resumes here** when `SIGCONT` is sent (e.g., `fg` in the shell).
   The handler then re-blocks `SIGTSTP`, reinstalls the custom handler, and returns.

`errno` is saved at handler entry and restored at exit because the handler calls
non-async-signal-safe functions (`eprintln!`, `sigaction`, `sigprocmask`) that
could modify `errno` while the interrupted code expects it to be unchanged.

The program also checks the initial `SIGTSTP` disposition with a raw `libc::sigaction`
query (null `newact` pointer). If the disposition is already `SIG_IGN` (e.g., the
program was started by a non-interactive shell), the handler is not installed —
the convention is to respect an inherited `SIG_IGN` for `SIGTSTP`.

**Crate usage:**

- `libc::__errno_location()` — async-signal-safe function that returns a pointer to
  the calling thread's `errno`. Used in the handler to save/restore `errno` around
  non-signal-safe output. Direct `libc` access is required because `rustix` and
  `nix` do not expose this function.
- `libc::sigaction` (raw, null `newact`) — used once at startup to *query* the
  current `SIGTSTP` disposition without changing it. `nix`'s `sigaction` always
  installs a new action, so the query-only case requires a direct `libc` call with
  a null new-action pointer.
- `nix::sys::signal::sigaction` with `SigHandler::SigDfl` — installs `SIG_DFL` for
  `SIGTSTP` inside the handler, replacing the custom handler so the re-raised
  signal will stop the process.
- `nix::sys::signal::raise(Signal::SIGTSTP)` — generates `SIGTSTP` from within the
  handler. The signal is blocked during handler execution, so it remains pending
  until `sigprocmask` unblocks it.
- `nix::sys::signal::sigprocmask(SIG_UNBLOCK, ...)` — removes `SIGTSTP` from the
  signal mask, delivering the pending signal and actually suspending the process.
  `SIG_SETMASK` with the saved previous mask is called on resume to restore the
  original mask.
- `nix::unistd::pause` — the main loop's wait primitive; returns `EINTR` when any
  signal arrives, allowing `Main` to be printed on each `SIGCONT`.

---

### `orphaned_pgrp_SIGHUP` — [`src/bin/orphaned_pgrp_SIGHUP.rs`](src/bin/orphaned_pgrp_SIGHUP.rs)

**TLPI §34.7** | C source: [`orphaned_pgrp_SIGHUP.c`](https://man7.org/tlpi/code/online/dist/pgsjc/orphaned_pgrp_SIGHUP.c.html)

Demonstrates the kernel's automatic `SIGHUP` + `SIGCONT` delivery to a newly
orphaned process group that contains stopped members.

**What it shows:**

A process group becomes *orphaned* (POSIX 1003.1 definition) when no member has a
parent in a different process group within the same session. In practice this most
often happens when the last process in the parent generation exits.

The program forks one child per argument. Children started with `s` call
`raise(SIGSTOP)` to stop themselves immediately. Children started with `p` call
`pause()` and continue running. After 3 seconds the parent exits, which orphans
the entire process group. At that point:

- If **any** member of the group was stopped, the kernel sends `SIGHUP` to *all*
  members of the group, followed immediately by `SIGCONT` to wake the stopped
  members.
- If no member was stopped, neither signal is sent automatically.

This behaviour exists to ensure that stopped processes are never silently abandoned
without a chance to clean up.

**Crate usage:**

- `nix::sys::signal::raise(Signal::SIGSTOP)` — the `s` children stop themselves.
  `SIGSTOP` (unlike `SIGTSTP`) cannot be caught, blocked, or ignored; the process
  unconditionally stops.
- `nix::sys::signal::sigaction` — installs the same handler for both `SIGHUP` and
  `SIGCONT`, allowing both delivery events to be logged.
- `nix::unistd::fork` — each child is forked from the single-threaded parent. After
  `fork`, children call `libc::_exit` to avoid running `atexit` handlers and
  double-flushing inherited stdio buffers.
- `nix::unistd::alarm::set(60)` — a fallback timer in the `p` children so they
  exit even if `SIGHUP` never arrives.
- `nix::unistd::pause` — suspends `p` children until any signal is delivered.
- `libc::_exit` — used in child processes after their signal handler fires to exit
  without running atexit handlers or flushing stdio.
- `std::thread::sleep(Duration::from_secs(3))` — gives all children time to reach
  their final state (stopped or paused) before the parent exits and the group
  becomes orphaned. This is the same `sleep(3)` call as in the C original.

---

## Crate dependency rationale

| Crate | Why used |
|---|---|
| `nix` | `fork`, `setsid`, `setpgid`, `sigaction`, `sigprocmask`, `raise`, `pause`, `alarm`, `getpid`/`getpgrp`/`getsid` — all POSIX process/signal primitives with typed Rust wrappers |
| `rustix` | `tcgetpgrp`, `isatty`, `open` — terminal-query and filesystem calls; also `stdin()`/`stdout()`/`stderr()` as typed `BorrowedFd` values |
| `libc` | `_exit(2)` (post-fork), raw `sigaction` query-only (null newact), `__errno_location` in signal handlers — three cases where neither `nix` nor `rustix` exposes the needed interface |
| `anyhow` | Error propagation in `main()` |

---

## Running the examples

```bash
# Build all binaries
cargo build -p pgsjc

# §34.2: setsid — new session, no controlling terminal
cargo run -p pgsjc --bin t_setsid

# §34.3: SIGHUP to foreground group only (run in a terminal emulator, then close it)
cargo run -p pgsjc --bin catch_SIGHUP        # both parent and child in same group
cargo run -p pgsjc --bin catch_SIGHUP -- x   # child moves to new group, avoids SIGHUP

# §34.4: SIGHUP when session leader exits (run as shell session leader)
# exec replaces the shell: the process becomes the session leader
exec cargo run -p pgsjc --bin disc_SIGHUP -- s d > /tmp/sig.log 2>&1

# §34.5: job-control pipeline (run in an interactive terminal, press Ctrl-Z / fg / Ctrl-C)
cargo run -p pgsjc --bin job_mon | cargo run -p pgsjc --bin job_mon

# §34.6: correct SIGTSTP handler (press Ctrl-Z, then fg)
cargo run -p pgsjc --bin handling_SIGTSTP

# §34.7: orphaned process group SIGHUP+SIGCONT
cargo run -p pgsjc --bin orphaned_pgrp_SIGHUP -- s s p   # two stopped + one paused
```

---

## Key Linux kernel behaviours illustrated

1. **`setsid` EPERM guard** — the kernel rejects `setsid` from a process group
   leader to prevent a PID from being used as both PGID and SID simultaneously.
   The fix is always: `fork()`, let the parent exit, call `setsid` in the child.

2. **Foreground-group scoping of `SIGHUP`** — terminal-close `SIGHUP` goes only to
   the foreground group, not the whole session. `setpgid(0,0)` is the escape hatch.

3. **Session-leader exit triggers `SIGHUP`** — when a session leader that has a
   controlling terminal exits, `SIGHUP` is sent to the foreground process group of
   that terminal (POSIX §11.1.2).

4. **`SIGTSTP` vs `SIGSTOP`** — `SIGTSTP` is catchable/blockable; `SIGSTOP` is
   not. A `SIGTSTP` handler must reset to `SIG_DFL` and re-raise to actually stop
   the process, then reinstate the handler after `SIGCONT`.

5. **Orphaned-group SIGHUP+SIGCONT** — if a process group transitions to orphaned
   status and contains any stopped member, POSIX mandates `SIGHUP` then `SIGCONT`
   to the whole group. This prevents stopped background jobs from being lost.

6. **Pipeline process-group sharing** — the shell's job control requires that all
   pipeline stages share a PGID before any stage begins executing, so that a single
   terminal signal reaches every stage atomically.
