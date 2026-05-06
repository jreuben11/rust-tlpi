# procexec — Process Creation and Program Execution (TLPI §24–28)

This crate contains Rust ports of the TLPI example programs covering the full
lifecycle of Linux processes: creating them via `fork(2)`, replacing their image
via the `exec(2)` family, collecting exit status via `wait(2)`/`waitpid(2)`,
understanding vfork/clone primitives, signal-based coordination between parent and
child, zombie and orphan process semantics, the `system(3)` library call, process
accounting, and the low-level `clone(2)`/`clone3(2)` interfaces.

**Key Linux concepts covered:**

- `fork(2)` copy-on-write (CoW) semantics: the child gets a logical copy of the
  parent's virtual address space at fork time, but physical pages are shared until
  either process writes; only then does the kernel copy the page. This makes `fork`
  extremely cheap for the read-only case (e.g., fork-then-exec).
- `exec(2)` image replacement: `execve` is the only true syscall; all library
  variants (`execl`, `execlp`, `execle`, `execv`, `execvp`, `execvpe`) are libc
  wrappers. On success the caller's text, data, bss, heap, and stack are replaced
  with the new program; the PID is unchanged; file descriptors survive unless
  `O_CLOEXEC` / `FD_CLOEXEC` is set.
- `wait`/`waitpid` status encoding: the kernel stores exit information in an `int`
  using bit-field conventions decoded by the `W*` macros in C. The `nix` crate's
  `WaitStatus` enum makes each case (`Exited`, `Signaled`, `Stopped`, `Continued`)
  a typed variant, eliminating manual bit manipulation.
- `vfork(2)`: the child runs in the parent's virtual address space and the parent
  is suspended until the child calls `execve` or `_exit`. No CoW copy is made. The
  child must avoid any function that modifies memory (including stdio) and must not
  call `exit(3)` (which flushes buffers and runs atexit handlers).
- `clone(2)` / `clone3(2)`: the underlying primitive for both `fork` and
  `pthread_create`. Flag bits select which kernel resources (address space, fd
  table, filesystem state, signal handlers) are shared vs. copied. Namespace flags
  (`CLONE_NEWUTS`, `CLONE_NEWPID`, etc.) create fresh kernel namespaces.
- Zombie and orphan processes: a zombie persists in the process table after exit
  until the parent calls `wait`. An orphan is a child whose parent exits first; the
  kernel reparents it to PID 1 (or the nearest `PR_SET_CHILD_SUBREAPER`).
- Process accounting: when enabled via `acct(2)`, the kernel appends a binary
  record to a designated file every time a process terminates.

**TLPI reference:** Chapters 24–28 (§24–§28).
Book home page: <https://man7.org/tlpi/>
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Binaries

### `t_fork` — [`src/bin/t_fork.rs`](src/bin/t_fork.rs)
**TLPI §24.2** | C source: [`t_fork.c`](https://man7.org/tlpi/code/online/dist/procexec/t_fork.c.html)

The simplest possible fork demonstration. `fork(2)` creates a nearly identical
copy of the calling process: both processes resume execution from the instruction
immediately after the `fork` call. The only observable difference is the return
value — the child receives 0, the parent receives the child's PID. File
descriptors, signal dispositions, and virtual memory mappings (as copy-on-write
pages) are all inherited. After forking, the parent calls `waitpid(2)` to collect
the child's exit status and remove the zombie entry from the kernel's process table;
without this, the child lingers as a zombie until the parent itself exits (at which
point init adopts and reaps it).

**Crate usage:**
- `nix::unistd::fork` — wraps the `fork(2)` syscall, returning the type-safe
  `ForkResult` enum (`Parent { child }` / `Child`) that eliminates the error-prone
  `if pid == 0` C idiom.
- `nix::unistd::getppid` — `getppid(2)` returns the parent's PID; in the child,
  this is the PID of the process that called `fork`.
- `nix::sys::wait::waitpid` — `waitpid(2)` blocks until the specified child changes
  state. Passing `None` for options waits only for exit (not stop/continue).

---

### `child_status` — [`src/bin/child_status.rs`](src/bin/child_status.rs)
**TLPI §26.1** | C source: [`child_status.c`](https://man7.org/tlpi/code/online/dist/procexec/child_status.c.html)

Demonstrates the two most common wait outcomes: normal exit and signal termination.
The program forks two children: the first calls `std::process::exit(42)`, which the
kernel encodes as `WIFEXITED=true`, `WEXITSTATUS=42`; the second raises `SIGABRT`,
which has the default disposition of core-dump-and-terminate, encoded as
`WIFSIGNALED=true`, `WTERMSIG=SIGABRT`. In Rust these raw bit-field encodings are
automatically decoded into the `WaitStatus::Exited(pid, code)` and
`WaitStatus::Signaled(pid, sig, core_dumped)` variants by the `nix` crate, making
the intent self-documenting.

**Crate usage:**
- `nix::sys::wait::WaitStatus` — typed enum wrapping the integer encoding that C
  decodes with `WIFEXITED`, `WIFSIGNALED`, `WEXITSTATUS`, `WTERMSIG`, `WCOREDUMP`.
- `nix::sys::signal::raise` — `raise(3)` sends a signal to the calling thread; used
  here to deliver `SIGABRT` to the child, triggering core-dump behaviour.

---

### `t_execve` — [`src/bin/t_execve.rs`](src/bin/t_execve.rs)
**TLPI §27.2** | C source: [`t_execve.c`](https://man7.org/tlpi/code/online/dist/procexec/t_execve.c.html)

The fundamental exec demonstration. `execve(2)` is the single Linux syscall that
replaces a process image. It accepts three arguments: the pathname of the new
executable, a null-terminated `argv` array, and a null-terminated `envp` array. The
calling process's text, initialised data, uninitialised data (bss), heap, and stack
are all discarded; only the PID, open file descriptors (minus `O_CLOEXEC` ones), and
a few other attributes survive. On success `execve` never returns to the caller; the
next instruction executed is the new program's entry point.

**Crate usage:**
- `nix::unistd::execve` — safe Rust wrapper for `execve(2)` that takes `&CStr`
  path and `&[CString]` slices for argv/envp, building the null-terminated pointer
  arrays internally. Returns `Err` only if the exec fails (e.g. `ENOENT`, `EACCES`).

---

### `closeonexec` — [`src/bin/closeonexec.rs`](src/bin/closeonexec.rs)
**TLPI §27.4** | C source: [`closeonexec.c`](https://man7.org/tlpi/code/online/dist/procexec/closeonexec.c.html)

Illustrates the close-on-exec mechanism. By default, all open file descriptors are
inherited across `execve(2)` — a security and resource leak risk for long-running
servers that exec helper programs. Setting `O_CLOEXEC` at open time (or `FD_CLOEXEC`
via `fcntl(F_SETFD)`) instructs the kernel to close the descriptor atomically during
`execve`. Using `O_CLOEXEC` at open time is preferred over a subsequent `fcntl` call
because in a multithreaded program another thread could `fork` between the `open` and
`fcntl`, inheriting the descriptor in the child before it is marked for closure.

This binary opens `/dev/null` twice — once without `O_CLOEXEC` and once with it —
then exec's `ls /proc/self/fd`. Only the plain file descriptor number appears in the
output; the `O_CLOEXEC` one is gone.

**Crate usage:**
- `rustix::fs::open` with `OFlags::CLOEXEC` — sets `O_CLOEXEC` atomically at kernel
  open time using the `rustix` safe syscall layer.
- `nix::unistd::execve` — replaces the process image; the kernel applies all
  `FD_CLOEXEC` markers before the new image receives control.

---

### `fork_file_sharing` — [`src/bin/fork_file_sharing.rs`](src/bin/fork_file_sharing.rs)
**TLPI §24.2** | C source: [`fork_file_sharing.c`](https://man7.org/tlpi/code/online/dist/procexec/fork_file_sharing.c.html)

Demonstrates that `fork(2)` duplicates the file-descriptor *table* but not the
underlying kernel open-file *descriptions*. Each entry in the process's fd table is
a reference to a `struct file` in the kernel. After fork, both parent and child hold
references to the **same** `struct file` objects, sharing the file offset, status
flags, and access mode. A `write(2)` in the child advances the shared file offset;
the parent's next `write` begins where the child left off — this is confirmed by
writing "child" and "parent" to an anonymous tmpfile and reading both back.

This behaviour contrasts with two independent `open(2)` calls on the same path,
which would produce two separate `struct file` objects with independent offsets.

**Crate usage:**
- `rustix::fs::open` with `OFlags::TMPFILE` — creates an unnamed inode in the given
  directory without a directory entry; the file is automatically deleted when all
  references are closed. `/dev/shm` (tmpfs) is used instead of `/tmp` because Docker's
  default overlayfs storage driver does not implement the `O_TMPFILE` vfs operation.
- `nix::unistd::fork` / `nix::sys::wait::waitpid` — create the child and reap it.
- `libc::_exit` — terminates the child without flushing stdio buffers or running
  atexit handlers, avoiding double-flush of the parent's buffers.

---

### `envargs` — [`src/bin/envargs.rs`](src/bin/envargs.rs)
**TLPI §6.3** | C source: [`envargs.c`](https://man7.org/tlpi/code/online/dist/procexec/envargs.c.html)

A simple target binary used by the exec demos (`t_execve`, `t_execle`, etc.). It
prints every element of `argv` and every environment variable, letting the caller
verify exactly which arguments and environment the `execve` call delivered. The
kernel places both arrays on the new process's initial stack frame before
transferring control to the program entry point; `std::env::args()` and
`std::env::vars()` read them from there.

No special crate usage; uses only the Rust standard library.

---

### `fork_whos_on_first` — [`src/bin/fork_whos_on_first.rs`](src/bin/fork_whos_on_first.rs)
**TLPI §24.4** | C source: [`fork_whos_on_first.c`](https://man7.org/tlpi/code/online/dist/procexec/fork_whos_on_first.c.html)

After `fork(2)`, the Linux scheduler decides independently which process runs first.
Historically Linux ran the parent first to avoid wasting a CoW copy if the child
immediately exec'd, but this was changed across kernel versions and can be controlled
via `/proc/sys/kernel/sched_child_runs_first`. This binary forks N children in a
loop, with each process printing "parent" or "child" via a direct `write(2)` call,
allowing the caller to observe the actual scheduling interleave.

**Crate usage:**
- `nix::sys::wait::wait` — `wait(2)` without a specific PID; reaps any child.
- `libc::_exit` — avoids running parent's atexit handlers and flushing parent's
  stdio buffers in the child (important when forking in a loop).

---

### `fork_sig_sync` — [`src/bin/fork_sig_sync.rs`](src/bin/fork_sig_sync.rs)
**TLPI §24.5** | C source: [`fork_sig_sync.c`](https://man7.org/tlpi/code/online/dist/procexec/fork_sig_sync.c.html)

After fork, neither parent nor child can rely on a specific execution order. When
the parent must wait for the child to complete some initialisation before proceeding,
the correct pattern is: (1) block the synchronisation signal before fork so it
cannot be lost if the child runs first; (2) install a no-op handler so the signal
interrupts `sigsuspend` rather than being ignored or causing termination; (3) child
does its work then `kill(ppid, SIGUSR1)`; (4) parent atomically unblocks and waits
via `sigsuspend`, which avoids the TOCTTOU race of `sigprocmask(UNBLOCK)` followed
by `pause()`.

**Crate usage:**
- `nix::sys::signal::sigprocmask` — `sigprocmask(2)` modifies the calling thread's
  signal mask; `SIG_BLOCK` adds signals, `SIG_SETMASK` replaces the entire mask.
- `nix::sys::signal::sigaction` — installs a signal handler via `sigaction(2)`;
  the `unsafe` block is required because the handler is a raw C function pointer.
- `nix::sys::signal::SigSet::suspend` — wraps `sigsuspend(2)`, which atomically
  replaces the signal mask and suspends the calling thread until a signal arrives,
  then restores the previous mask.
- `nix::sys::signal::kill` — `kill(2)` sends a signal to a process by PID.

---

### `fork_stdio_buf` — [`src/bin/fork_stdio_buf.rs`](src/bin/fork_stdio_buf.rs)
**TLPI §25.1** | C source: [`fork_stdio_buf.c`](https://man7.org/tlpi/code/online/dist/procexec/fork_stdio_buf.c.html)

User-space I/O buffers reside in the process's address space and are therefore
duplicated by `fork`. If data has been written to a `BufWriter` (equivalent to C's
fully-buffered `FILE*`) but not yet flushed to the kernel, both parent and child
inherit the same unflushed bytes. When each process eventually flushes (on drop in
Rust, on `fclose`/`exit` in C), the bytes are written twice. The effect is most
visible when stdout is redirected to a file or pipe rather than a terminal, because
terminal stdout is line-buffered and flushes on `\n` before the fork.

Direct `write(2)` via `nix::unistd::write` bypasses user-space buffering and
therefore appears exactly once regardless of fork.

**Crate usage:**
- `nix::unistd::write` — direct `write(2)` syscall bypassing the `std::io` buffer
  layer; illustrates the difference between kernel-side and user-space I/O.
- `nix::sys::wait::wait` — reaps the child after it exits.

---

### `t_vfork` — [`src/bin/t_vfork.rs`](src/bin/t_vfork.rs)
**TLPI §24.6** | C source: [`vfork.c`](https://man7.org/tlpi/code/online/dist/procexec/vfork.c.html)

`vfork(2)` is an optimised variant of `fork` intended for the fork-then-exec idiom.
Unlike `fork`, it does not create a copy of the parent's address space: the child
runs directly in the parent's virtual memory. Two consequences follow:
(1) the child must not call any function that modifies memory or returns from the
caller (it may only call `execve` or `_exit`);
(2) the parent is suspended in the kernel until the child exits or exec's.

This binary uses a `static AtomicI32` to demonstrate the shared-address-space
semantics: the child stores a new value and the parent reads it after `vfork`
returns. The child uses `libc::write` directly rather than `println!` because
calling into the Rust formatting machinery from a vfork child is unsafe (it would
modify the parent's heap-allocated format buffers). `libc::_exit(0)` terminates the
child without running destructors or flushing stdio.

**Crate usage:**
- `libc::vfork` — `vfork(2)` is deprecated in the `libc` crate (libc issue #1596)
  but no safe alternative exists for demonstrating the §24.6 semantics; a
  `#[allow(deprecated)]` annotation is required.
- `libc::write` / `libc::_exit` — async-signal-safe, vfork-safe I/O and exit.

---

### `vfork_fd_test` — [`src/bin/vfork_fd_test.rs`](src/bin/vfork_fd_test.rs)
**TLPI §24.6 (Exercise 24-2)** | C source: (exercise)

While `vfork` shares the parent's virtual address space, it does **not** share the
kernel-side file-descriptor table: each process has its own fd table even under
`vfork`. A `close(2)` in the child removes the fd only from the child's table; the
parent's fd remains open. This binary verifies that behaviour: the child closes
`STDOUT_FILENO`, the parent resumes, and the parent's first `close(STDOUT_FILENO)`
succeeds (the fd is still open), while the second fails with `EBADF`. Results are
printed to stderr since stdout is closed before any output is attempted.

**Crate usage:**
- `libc::vfork` / `libc::close` / `libc::_exit` — raw libc calls used throughout
  because the child must not call any function that might modify the parent's memory.

---

### `t_execl` — [`src/bin/t_execl.rs`](src/bin/t_execl.rs)
**TLPI §27.2** | C source: [`t_execl.c`](https://man7.org/tlpi/code/online/dist/procexec/t_execl.c.html)

The C `execl(3)` function is a varargs wrapper around `execve(2)` that inherits the
caller's environment. Rust has no variadic exec function, so the idiomatic equivalent
is `nix::unistd::execv`, which takes a `&[CString]` slice for argv and implicitly
passes the calling process's environment (i.e. `environ`). This demo modifies `USER`
in the environment before exec'ing `/usr/bin/printenv USER`, confirming that the
modification carries through to the new image.

**Crate usage:**
- `nix::unistd::execv` — `execve(2)` variant that inherits the caller's environment
  (`envp = environ`); takes path + argv slice.

---

### `t_execle` — [`src/bin/t_execle.rs`](src/bin/t_execle.rs)
**TLPI §27.2** | C source: [`t_execle.c`](https://man7.org/tlpi/code/online/dist/procexec/t_execle.c.html)

The C `execle(3)` variant allows the caller to pass an explicit `envp` instead of
inheriting `environ`. The Rust equivalent is `nix::unistd::execve` with both argv
and envp provided. This demo execs `/usr/bin/printenv GREET BYE` with a custom
two-variable environment `["GREET=salut", "BYE=adieu"]`; the new process image
starts with exactly those two variables, demonstrating that `execve` completely
replaces the environment rather than merging with it.

**Crate usage:**
- `nix::unistd::execve` — `execve(2)` with explicit envp; the new process image
  sees only the provided environment variables.

---

### `t_execlp` — [`src/bin/t_execlp.rs`](src/bin/t_execlp.rs)
**TLPI §27.2** | C source: [`t_execlp.c`](https://man7.org/tlpi/code/online/dist/procexec/t_execlp.c.html)

The C `execlp(3)` function searches the `PATH` environment variable when the
filename contains no `/`. The Rust equivalent is `nix::unistd::execvp`. This demo
passes the bare name `"echo"` (no path prefix), triggering the PATH-search code path
in the kernel loader, which iterates through each colon-separated directory until it
finds an executable named `echo`.

**Crate usage:**
- `nix::unistd::execvp` — `execvpe(2)` variant that searches `PATH` for the
  filename; takes the bare program name and an argv slice.

---

### `execlp` — [`src/bin/execlp.rs`](src/bin/execlp.rs)
**TLPI §27.2 (Exercise 27-2)** | C source: (exercise)

A manual implementation of `execlp(3)` semantics, demonstrating how PATH-search
works: split `PATH` on `:`, prepend each directory to the filename, attempt `execv`
on each candidate. POSIX specifies that if any attempt fails with `EACCES` (the
file exists but is not executable), that error should be returned after exhausting
all PATH entries (taking priority over `ENOENT`). An empty PATH component means the
current directory (`.`). If the filename contains `/`, PATH-search is skipped and
the path is used directly.

**Crate usage:**
- `nix::unistd::execv` — exec with explicit path; called for each PATH candidate.
- `nix::errno::Errno` — typed error values; `EACCES` and `ENOENT` used for POSIX
  error-priority logic.
- `std::env::split_paths` — parses `PATH` respecting colon separators and empty
  components, returning `PathBuf` values.

---

### `necho_argv` — [`src/bin/necho.rs`](src/bin/necho.rs)
**TLPI §6.6 / §27** | C source: [`necho_argv.c`](https://man7.org/tlpi/code/online/dist/procexec/necho_argv.c.html)

A minimal argv printer used as a target for exec family demonstrations. Each element
of `argv` is printed on its own line with its index. Exec'ing this binary lets the
caller verify exactly which `argv[0]`, `argv[1]`, … values the exec call delivered
to the new process image. No special crate usage; standard library only.

---

### `print_wait_status` — [`src/bin/print_wait_status.rs`](src/bin/print_wait_status.rs)
**TLPI §26.1** | C source: [`print_wait_status.c`](https://man7.org/tlpi/code/online/dist/procexec/print_wait_status.c.html)

In TLPI the C `print_wait_status` function is a library utility shared by many
examples. This binary exercises all four `waitpid` status variants in sequence by
forking dedicated children for each case:

1. **Normal exit** — child calls `exit(42)`; parent observes `WaitStatus::Exited(_, 42)`.
2. **Signal termination** — child raises `SIGABRT`; parent observes `WaitStatus::Signaled(_, SIGABRT, _)`.
3. **Stopped** — parent sends `SIGSTOP` to child and waits with `WUNTRACED`; observes `WaitStatus::Stopped(_, SIGSTOP)`.
4. **Continued** — parent sends `SIGCONT` and waits with `WCONTINUED`; observes `WaitStatus::Continued(_)`.

The `format_status` helper is unit-tested independently of forking.

**Crate usage:**
- `nix::sys::wait::WaitPidFlag` — `WUNTRACED` causes `waitpid` to return when a
  child is stopped (not just terminated); `WCONTINUED` causes return when a stopped
  child is resumed.
- `nix::unistd::pause` — `pause(2)` suspends the child until any signal arrives;
  used to keep the child alive long enough for the parent to send `SIGSTOP`.
- `nix::sys::signal::kill` — sends `SIGSTOP`, `SIGCONT`, and `SIGTERM` to the child.

---

### `multi_wait` — [`src/bin/multi_wait.rs`](src/bin/multi_wait.rs)
**TLPI §26.1** | C source: [`multi_wait.c`](https://man7.org/tlpi/code/online/dist/procexec/multi_wait.c.html)

Forks one child per command-line sleep-time argument. Each child sleeps for the
specified duration then exits. The parent calls `wait(2)` in a loop, printing the
PID and status of each child as it terminates. `wait` returns children in
termination order (not creation order): whichever child finishes first is reaped
first. The loop exits when `wait` returns `ECHILD`, meaning all children have been
reaped.

**Crate usage:**
- `nix::sys::wait::wait` — `wait(2)` without PID filter; returns the next
  terminated child.
- `nix::errno::Errno::ECHILD` — the error returned by `wait(2)` when there are no
  more children to reap; used as the loop termination condition.
- `nix::unistd::sleep` — `sleep(3)` in the child.

---

### `multi_SIGCHLD` — [`src/bin/multi_SIGCHLD.rs`](src/bin/multi_SIGCHLD.rs)
**TLPI §26.3** | C source: [`multi_SIGCHLD.c`](https://man7.org/tlpi/code/online/dist/procexec/multi_SIGCHLD.c.html)

Asynchronous child reaping using a `SIGCHLD` handler. Because `SIGCHLD` signals are
not queued — if N children exit simultaneously the parent may receive only one
delivery — the handler calls `waitpid(-1, WNOHANG)` in a loop to drain all
available zombies before returning. An `AtomicI32` counter (`NUM_LIVE`) tracks the
number of still-running children; the main loop uses `sigsuspend` to sleep until the
counter reaches zero.

Blocking `SIGCHLD` before the first `fork` prevents a race where a child exits
before the parent reaches `sigsuspend` and the signal is lost. The handler saves and
restores `errno` because `waitpid(2)` may modify it — a mandatory practice for any
async-signal-safe code that calls errno-setting syscalls.

**Crate usage:**
- `libc::__errno_location` — direct errno save/restore inside the signal handler;
  no nix/rustix wrapper exists for this pattern.
- `libc::waitpid(-1, null_mut(), WNOHANG)` — used inside the signal handler because
  this is async-signal-safe (POSIX specifies `waitpid` as AS-safe); nix's `waitpid`
  is not called because its return type involves heap allocation which is not AS-safe.
- `nix::sys::signal::SigSet::suspend` — wraps `sigsuspend(2)` for atomic
  unblock-and-wait in the main loop.

---

### `make_zombie` — [`src/bin/make_zombie.rs`](src/bin/make_zombie.rs)
**TLPI §26.2** | C source: [`make_zombie.c`](https://man7.org/tlpi/code/online/dist/procexec/make_zombie.c.html)

A zombie process is one that has called `exit(2)` but whose parent has not yet
called `wait(2)`. The kernel retains a minimal process-table entry (exit status,
PID, accounting information) until the parent reaps it. Sending `SIGKILL` to a
zombie has no effect — the process is already dead; the signal is simply discarded.
Only `wait` by the parent (or adoption-and-reaping by init when the parent exits)
removes the zombie entry.

The binary creates a zombie by forking a child that immediately calls `_exit(0)`,
then polls `/proc/<child>/status` for the `Z (zombie)` state string, sends
`SIGKILL` (to confirm it has no effect), and finally reaps the zombie with
`waitpid`.

**Crate usage:**
- `std::fs::read_to_string` — reads `/proc/<pid>/status` to inspect the process
  state field; the `Z (zombie)` string confirms zombie state.
- `nix::sys::signal::kill` with `Signal::SIGKILL` — demonstrates that SIGKILL is
  silently ignored by the kernel for zombie processes.

---

### `orphan` — [`src/bin/orphan.rs`](src/bin/orphan.rs)
**TLPI §26.2** | C source: [`orphan.c`](https://man7.org/tlpi/code/online/dist/procexec/orphan.c.html)

When a parent exits before its child, the child is **orphaned**: the kernel
automatically reparents it to PID 1 (traditional `init`) or the nearest ancestor
that has called `prctl(PR_SET_CHILD_SUBREAPER, 1)`. On modern Linux with systemd,
this is typically the user's session manager rather than PID 1 directly. The child
polls `/proc/self/status` for the `PPid:` field in a loop until it changes from the
original parent's PID to the new adopter, confirming that reparenting has occurred.

**Crate usage:**
- `nix::unistd::getppid` / `nix::unistd::getpid` — `getppid(2)` and `getpid(2)`.
- `std::fs::read_to_string` on `/proc/<pid>/status` — reads the `PPid:` field as a
  more reliable reparenting indicator (avoids a race in `getppid` caching).
- `nix::unistd::sleep` — sleep between polling iterations.

---

### `t_system` — [`src/bin/t_system.rs`](src/bin/t_system.rs)
**TLPI §27.6** | C source: [`t_system.c`](https://man7.org/tlpi/code/online/dist/procexec/t_system.c.html)

A driver for the `system(3)` interface. `system(3)` is a libc convenience wrapper
that forks, execs `/bin/sh -c <command>`, and waits for the shell to finish,
returning the shell's exit status. This binary accepts shell commands as CLI
arguments and runs each in sequence, translating the `std::process::ExitStatus` into
the `nix::WaitStatus` representation for uniform status display.

The implementation uses `std::process::Command` (which internally calls `posix_spawn`
or fork+exec) rather than the raw `fork`/`execv` pattern of `simple_system.rs`,
demonstrating the stdlib-level equivalent of `system(3)`.

**Crate usage:**
- `std::process::Command` — high-level process spawning; handles fork, exec, and
  wait internally.
- `std::os::unix::process::ExitStatusExt::signal` — on Unix, an `ExitStatus` with
  no exit code was terminated by a signal; this extension method retrieves it.
- `nix::sys::wait::WaitStatus` — used for uniform status display, translated from
  `std::process::ExitStatus`.

---

### `simple_system` — [`src/bin/simple_system.rs`](src/bin/simple_system.rs)
**TLPI §27.7** | C source: [`simple_system.c`](https://man7.org/tlpi/code/online/dist/procexec/simple_system.c.html)

The simplest possible `system(3)` implementation: fork, exec `/bin/sh -c <command>`,
waitpid. This is correct for single-threaded programs with no `SIGCHLD` handler, but
has two well-known defects:
(1) if the caller has a `SIGCHLD` handler, the handler may reap the shell child
before `waitpid` sees it, causing `waitpid` to block or return an error;
(2) Ctrl-C sends `SIGINT` to both parent and child; the parent may exit when the
user intended only to interrupt the sub-command.

The function returns exit code 127 if `execv` fails, matching the POSIX convention
for "command not found or shell not executable".

**Crate usage:**
- `nix::unistd::fork` / `nix::unistd::execv` / `nix::sys::wait::waitpid` — the
  three primitives that compose a minimal `system()`.
- `libc::_exit(127)` — if `execv` fails, terminates the child with the POSIX
  "could not exec shell" exit code without running parent's cleanup.

---

### `system` — [`src/bin/system.rs`](src/bin/system.rs)
**TLPI §27.7** | C source: [`system.c`](https://man7.org/tlpi/code/online/dist/procexec/system.c.html)

The POSIX-correct `system(3)` implementation, addressing both defects of
`simple_system`. Three signal-management steps surround the fork:

1. **Block `SIGCHLD`** before fork: prevents the caller's `SIGCHLD` handler from
   reaping the shell child before `waitpid` in `my_system` runs.
2. **Ignore `SIGINT` and `SIGQUIT`** in the parent: pressing Ctrl-C should
   terminate only the sub-command's process group, not the parent.
3. **Restore everything** after `waitpid` returns, regardless of outcome.

The child restores `SIGINT`/`SIGQUIT` to `SIG_DFL` (unless the caller had them
ignored before calling `my_system`), and restores the original signal mask so the
shell receives signals as expected. `waitpid` loops on `EINTR` because the blocked
`SIGCHLD` may unblock and interrupt the wait call.

**Crate usage:**
- `nix::sys::signal::sigprocmask` / `sigaction` — precise control of signal masks
  and dispositions using `SIG_BLOCK`, `SIG_SETMASK`, `SigHandler::SigIgn`,
  `SigHandler::SigDfl`.
- `nix::errno::Errno::EINTR` — `waitpid` may return `EINTR` when a signal arrives
  during the wait; the implementation retries on this error.

---

### `exit_handlers` — [`src/bin/exit_handlers.rs`](src/bin/exit_handlers.rs)
**TLPI §25.1** | C source: [`exit_handlers.c`](https://man7.org/tlpi/code/online/dist/procexec/exit_handlers.c.html)

Rust's `Drop` trait is the idiomatic equivalent of C's `atexit(3)`. Values are
dropped in **reverse declaration order** when they go out of scope — the same
last-in-first-out order as C's atexit handlers. This binary registers three `Drop`
handlers and demonstrates two important differences from C:

- Normal `return` from `main()` runs all `Drop` impls (equivalent to `exit(3)` calling
  all atexit handlers).
- `std::process::exit()` calls libc's `exit(3)`, which runs C atexit handlers, but
  **skips Rust's `Drop`**: destructors are not called.
- `libc::_exit(2)` bypasses all cleanup — neither C atexit nor Rust Drop.

Run with `--no-drop` to observe that passing through `std::process::exit()` silently
skips the `Drop` impls.

**Crate usage:**
- No special crates; purely standard Rust with `Drop` trait implementation.

---

### `footprint` — [`src/bin/footprint.rs`](src/bin/footprint.rs)
**TLPI §24.3** | C source: [`footprint.c`](https://man7.org/tlpi/code/online/dist/procexec/footprint.c.html)

Illustrates the fork-and-contain idiom: fork a child to perform a large memory
allocation, then `wait` for it to exit. When the child calls `_exit`, the kernel
reclaims **all** of the child's pages; the parent's `VmRSS` is unchanged. This
pattern is useful for one-shot operations (e.g., parsing a large config file,
generating a report) where permanent heap growth is undesirable.

The C original uses `sbrk(0)` to report the program break. This port reads `VmRSS`
from `/proc/self/status` for a more accurate view of actual physical memory in use.
The `parse_vm_rss_kb` helper is unit-tested against synthesised `/proc` content.

**Crate usage:**
- `nix::unistd::fork` / `nix::sys::wait::wait` — create and reap the child.
- `std::fs::read_to_string("/proc/self/status")` — reads the kernel's memory
  accounting for the process; `VmRSS` is the resident set size in kilobytes.

---

### `pdeath_signal` — [`src/bin/pdeath_signal.rs`](src/bin/pdeath_signal.rs)
**TLPI §26.3.3** | C source: [`pdeath_signal.c`](https://man7.org/tlpi/code/online/dist/procexec/pdeath_signal.c.html)

Linux-specific `prctl(PR_SET_PDEATHSIG, signum)` requests that the calling thread
receive the specified signal when the thread that created it terminates. This enables
"watchdog" patterns: daemons or helper processes that should automatically die when
their launcher exits rather than surviving as orphans under init. The setting is
per-thread (not per-process) and is cleared on `execve(2)`.

The binary forks a child that installs a `SIGUSR1` handler, sets `PR_SET_PDEATHSIG`,
then calls `pause(2)`. The parent sleeps 200 ms then exits normally, triggering the
parent-death signal delivery to the child.

**Crate usage:**
- `nix::sys::prctl::set_pdeathsig` / `get_pdeathsig` — wraps `prctl(2)` with
  `PR_SET_PDEATHSIG` / `PR_GET_PDEATHSIG`; returns the current setting as
  `Option<Signal>`.
- `libc::pause` — `pause(2)` suspends the child until any signal arrives.
- `libc::write` in the signal handler — async-signal-safe I/O; `println!` is not
  async-signal-safe and must not be called from a signal handler.

---

### `demo_clone` — [`src/bin/demo_clone.rs`](src/bin/demo_clone.rs)
**TLPI §28.2** | C source: [`demo_clone.c`](https://man7.org/tlpi/code/online/dist/procexec/demo_clone.c.html)

Demonstrates `clone(2)` resource-sharing flags. `clone` is the primitive underlying
both `fork(2)` (no sharing) and `pthread_create` (full sharing). Optional flags
select which kernel resources the child shares with the parent:

- `CLONE_VM` — share virtual memory; child writes are immediately visible to parent.
- `CLONE_FILES` — share the file-descriptor table.
- `CLONE_FS` — share filesystem root, cwd, and umask.
- `CLONE_SIGHAND` — share signal dispositions.

Without `CLONE_VM` the child gets a CoW copy of the address space (identical to
`fork`); stores in the child are invisible to the parent. With `CLONE_VM`, the
`AtomicI32` written by the child is readable by the parent after `waitpid`.

**Crate usage:**
- `nix::sched::clone` — wraps `clone(2)` for resource-sharing flags (not namespace
  flags); takes a `Box<dyn FnOnce() -> isize>` callback and a mutable stack slice.
- `nix::sched::CloneFlags` — bitflags enum for `CLONE_VM`, `CLONE_FILES`,
  `CLONE_FS`, `CLONE_SIGHAND`.
- `libc::SIGCHLD` — passed as the child's exit signal so `waitpid` works normally.

---

### `t_clone` — [`src/bin/t_clone.rs`](src/bin/t_clone.rs)
**TLPI §28.2** | C source: [`t_clone.c`](https://man7.org/tlpi/code/online/dist/procexec/t_clone.c.html) **[A]**

Demonstrates `clone(2)` with Linux namespace-isolation flags: `CLONE_NEWUTS`,
`CLONE_NEWPID`, `CLONE_NEWIPC`, `CLONE_NEWNET`. Each flag places the child in a
freshly created, empty instance of the corresponding namespace. Changes made inside
(e.g. setting a new hostname with `sethostname(2)` inside `CLONE_NEWUTS`) are
completely invisible to the parent.

`CLONE_NEWPID` is particularly notable: the child's PID inside the new namespace is
always 1, regardless of the kernel-visible PID. If PID 1 in a PID namespace exits,
the kernel sends `SIGKILL` to all remaining processes in that namespace.

All namespace-creating flags require `CAP_SYS_ADMIN` (or an unprivileged user
namespace). This binary is `[A]`-tagged and exits immediately unless
`TLPI_ALLOW_DESTRUCTIVE=1` is set.

**Crate usage:**
- `nix::sched::clone` with `CloneFlags::CLONE_NEWUTS`, `CLONE_NEWPID`,
  `CLONE_NEWIPC`, `CLONE_NEWNET` — namespace-isolation flags.
- `libc::getpid()` inside the child — reads the namespace-local PID (which is 1 in
  a new PID namespace); `nix::unistd::getpid()` would return the same value but is
  not accessible from within the closure's `unsafe` block here.
- `libc::sethostname` — demonstrates UTS namespace isolation.

---

### `clone3` — [`src/bin/clone3.rs`](src/bin/clone3.rs)
**TLPI §28 supplement** | C source: (Linux 5.3+ extension) **[A]**

`clone3(2)` (Linux 5.3) is the extensible replacement for `clone(2)`. Parameters
are passed in a `clone_args` struct rather than individual CPU registers, enabling
future extension without ABI breakage. Key addition: `CLONE_PIDFD` atomically
delivers a file descriptor (pidfd) for the child back to the parent before the
syscall returns — there is no TOCTOU window between `fork` and `pidfd_open`. Even
if the child exits before the parent's first instruction, the pidfd uniquely and
safely refers to that child's kernel slot.

`exit_signal = SIGCHLD` in `clone_args` specifies the signal sent to the parent
when the child exits, enabling normal `waitpid` semantics. `stack=0` requests a
CoW address-space copy identical to `fork`.

This binary is `[A]`-tagged; `clone3` is best exercised inside an isolated container.

**Crate usage:**
- `libc::syscall(SYS_clone3, ...)` — no stable Rust crate wraps `clone3(2)`; the
  `libc::syscall` escape hatch is the correct approach per CLAUDE.md.
- `libc::clone_args` — C struct representing the `clone_args` kernel ABI.
- `std::os::fd::OwnedFd::from_raw_fd` — wraps the raw pidfd integer in an RAII
  type that closes the fd on drop.
- `nix::sys::wait::waitpid` — reaps the child after the pidfd has been obtained.

---

### `acct_on` — [`src/bin/acct_on.rs`](src/bin/acct_on.rs)
**TLPI §28.1** | C source: [`acct_on.c`](https://man7.org/tlpi/code/online/dist/procexec/acct_on.c.html) **[A]**

Enables or disables BSD-style process accounting via `acct(2)`. When accounting is
enabled, the kernel appends one `struct acct` record to the specified file each time
any process on the system terminates. Passing `NULL` to `acct(2)` disables it.
Requires `CAP_SYS_PACCT` (effectively root in most environments). The accounting
file must already exist; this binary creates it if necessary.

**Crate usage:**
- `libc::acct` — `acct(2)` is not wrapped by `rustix` or `nix`; the `libc` escape
  hatch is used.

---

### `acct_view` — [`src/bin/acct_view.rs`](src/bin/acct_view.rs)
**TLPI §28.2** | C source: [`acct_view.c`](https://man7.org/tlpi/code/online/dist/procexec/acct_view.c.html)

Reads and displays records from a process-accounting file in the original `struct
acct` format (version 2). The kernel writes one fixed-size binary record per
terminated process. CPU and memory usage fields are encoded as `comp_t`: a 16-bit
"mini float" with a 3-bit base-8 exponent and 13-bit mantissa. UID/GID are truncated
to 16 bits in this version.

The `Acct` struct is defined as `#[repr(C)]` with a compile-time size assertion
(`assert!(size_of::<Acct>() == 64)`) to catch layout mismatches. Records are read
with `read_exact` and reinterpreted via `ptr::read_unaligned` (safe because `buf`
has the correct alignment for a byte array). The `decode_comp_t` function and
`flag_str` helper are unit-tested.

**Crate usage:**
- No syscall crates; reads the accounting file using `std::fs::File` and
  `std::io::Read::read_exact`.
- `std::ptr::read_unaligned` — reinterprets a `&[u8]` buffer as `Acct` without
  requiring alignment; `unsafe` is justified by the compile-time size assertion and
  the `#[repr(C)]` layout guarantee.

---

### `acct_v3_view` — [`src/bin/acct_v3_view.rs`](src/bin/acct_v3_view.rs)
**TLPI §28.2** | C source: [`acct_v3_view.c`](https://man7.org/tlpi/code/online/dist/procexec/acct_v3_view.c.html)

Reads the extended `struct acct_v3` accounting format. Differences from `struct
acct`: UIDs and GIDs are full 32-bit values; PID and PPID fields are present;
elapsed time (`ac_etime`) is stored as a `f32` in seconds rather than a `comp_t`.
All CPU time fields remain `comp_t`-encoded. The layout is verified at compile time
against the 64-byte kernel record size.

**Crate usage:**
- Same approach as `acct_view`: `std::io::Read::read_exact` + `ptr::read_unaligned`,
  with the `AcctV3` struct declared `#[repr(C)]` and size-asserted at compile time.

---

## Crate summary

| Crate | APIs used | Rationale |
|---|---|---|
| `nix` | `fork`, `waitpid`, `wait`, `execv`, `execve`, `execvp`, `raise`, `kill`, `sigaction`, `sigprocmask`, `SigSet::suspend`, `pause`, `sleep`, `prctl::set_pdeathsig`, `sched::clone`, `CloneFlags` | POSIX process/signal API; typed safe wrappers preferred over raw libc |
| `rustix` | `fs::open` with `OFlags::TMPFILE`, `OFlags::CLOEXEC` | Preferred for filesystem operations; `rustix` is the primary syscall layer |
| `libc` | `vfork`, `acct`, `_exit`, `write`, `close`, `pause`, `waitpid` (in signal handler), `__errno_location`, `syscall(SYS_clone3)`, `clone_args`, `sethostname` | Required for: deprecated `vfork`; AS-safe signal handler code; `clone3(2)` (no rustix/nix wrapper); `acct(2)` (no rustix/nix wrapper) |
| `anyhow` | `Result`, `bail!`, `Context` | Error propagation in all binaries |

## Testing notes

Unit tests are embedded in the source files for all binaries with testable pure-Rust
logic: `format_status` helpers in `print_wait_status` and `multi_wait`, `comp_t`
decoding in `acct_view` and `acct_v3_view`, `parse_vm_rss_kb` in `footprint`,
`is_zombie` in `make_zombie`, `proc_ppid` in `orphan`, `parse_flags` in `t_clone`,
BufWriter behaviour in `fork_stdio_buf`, and atomic operations in `t_vfork` and
`multi_SIGCHLD`.

Binaries tagged `[A]` (`t_clone`, `clone3`, `acct_on`) require
`TLPI_ALLOW_DESTRUCTIVE=1` and a container environment with appropriate capabilities.
