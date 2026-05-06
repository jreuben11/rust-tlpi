# seccomp — Seccomp and Landlock (TLPI §63 supplement)

`seccomp(2)` with `SECCOMP_SET_MODE_FILTER` installs BPF programs that intercept
every syscall made by a thread.  The kernel evaluates the BPF program against the
`seccomp_data` struct (architecture, syscall number, arguments) and returns one of
several actions: `ALLOW`, `ERRNO(n)`, `TRAP`, `LOG`, `TRACE`, `USER_NOTIF`, or
`KILL_PROCESS`/`KILL_THREAD`.

Landlock LSM (Linux 5.13+) provides unprivileged filesystem and network sandboxing
through a ruleset file-descriptor mechanism: a process creates a ruleset, populates
it with per-path (or per-port) access-right grants, and applies it irreversibly to
itself via `restrict_self()`.  Unlike seccomp, Landlock does not require
`PR_SET_NO_NEW_PRIVS` and is ABI-versioned so it degrades gracefully on older kernels.

TLPI reference: Chapter 63 supplement.
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
TLPI book home: <https://man7.org/tlpi/>

---

## Background: seccomp modes

| Mode | `prctl` constant | BPF filter? | Description |
|------|-----------------|-------------|-------------|
| Strict | `SECCOMP_MODE_STRICT` | No | Allows only `read`, `write`, `_exit`, `sigreturn` |
| Filter | `SECCOMP_MODE_FILTER` | Yes | Full BPF program evaluated on every syscall |

`SECCOMP_MODE_FILTER` requires either `CAP_SYS_ADMIN` or `PR_SET_NO_NEW_PRIVS=1`
(set once, irreversible).  `libseccomp` calls `prctl(PR_SET_NO_NEW_PRIVS, 1)` on
`filter.load()` automatically when the process lacks the capability.

### seccomp return-action values

| `libseccomp` variant | Kernel constant | Kernel behaviour |
|---------------------|-----------------|-----------------|
| `ScmpAction::Allow` | `SECCOMP_RET_ALLOW` | Syscall executes normally |
| `ScmpAction::Errno(n)` | `SECCOMP_RET_ERRNO` | Syscall returns `-n`; errno set to `n` |
| `ScmpAction::Trap` | `SECCOMP_RET_TRAP` | `SIGSYS` delivered to thread; `si_syscall` carries number |
| `ScmpAction::Log` | `SECCOMP_RET_LOG` (Linux 4.14+) | Syscall proceeds; kernel writes audit record |
| `ScmpAction::Trace(n)` | `SECCOMP_RET_TRACE` | Notifies `ptrace` supervisor |
| `ScmpAction::Notify` | `SECCOMP_RET_USER_NOTIF` (Linux 5.0+) | Thread suspended; supervisor answers via notify fd |
| `ScmpAction::KillThread` | `SECCOMP_RET_KILL_THREAD` | Calling thread killed with `SIGSYS` (unblockable) |
| `ScmpAction::KillProcess` | `SECCOMP_RET_KILL_PROCESS` | Entire process killed (Linux 4.14+) |

---

## Crate inventory

| Crate | Role |
|-------|------|
| `libseccomp` | BPF filter construction, loading, notification API |
| `landlock` | Landlock ruleset creation, path/port rules, `restrict_self` |
| `nix` | `fork`, `execvp`, `waitpid`, `pipe`, `getuid`, `getppid`, `sigaction`, `ptrace` |
| `libc` | Raw constants (`EACCES`, `EPERM`, `SIGKILL`, `O_ACCMODE`), `PTRACE_SECCOMP_GET_FILTER`, `sigaction` struct for SIGSYS handler |
| `rustix` | `getpid` (VDSO-cached; contrast with `libc::getpid` for direct syscall observation) |
| `anyhow` | Error propagation in binary `main()` |
| `tempfile` | Temp directories in `landlock_refer` and tests |

---

## Binaries

### `seccomp_deny_open` — [`src/bin/seccomp_deny_open.rs`](src/bin/seccomp_deny_open.rs)

**TLPI §63.5 — Block `open(2)` and `openat(2)` with `SECCOMP_RET_ERRNO`**

The simplest useful seccomp filter: default action is `ALLOW`; two explicit rules
return `EACCES` for `open(2)` and `openat(2)`.  After `filter.load()`, every
subsequent call to either syscall from this process returns `-EACCES` without
executing.

**Why both `open` and `openat`?**
On x86-64, glibc's `open(3)` wrapper calls `openat(2)` (with `AT_FDCWD` as
`dirfd`).  Blocking only `open` leaves `openat` open.  Both must be named.

**Crate usage:**
- `libseccomp::ScmpFilterContext::new_filter(ScmpAction::Allow)` — constructs a
  BPF program skeleton with a default `ALLOW` catch-all; libseccomp JIT-compiles
  the final bytecode on `load()`.
- `ScmpSyscall::from_name("open")` — resolves the syscall name to its
  architecture-specific number; returns `Err` for unknown names (tested).
- `filter.add_rule(ScmpAction::Errno(libc::EACCES), sc)` — appends a BPF `RET`
  instruction for the given syscall number.
- `filter.load()` — calls `prctl(PR_SET_NO_NEW_PRIVS, 1)` then
  `seccomp(SECCOMP_SET_MODE_FILTER, 0, &prog)`; the BPF program is now active for
  the process and all future children.
- `libc::EACCES` — the errno value embedded in the 16-bit data field of
  `SECCOMP_RET_ERRNO`.

---

### `seccomp_logging` — [`src/bin/seccomp_logging.rs`](src/bin/seccomp_logging.rs)

**TLPI §63.5 — Log syscalls to the kernel audit ring without blocking them**

`SECCOMP_RET_LOG` (Linux 4.14+) allows a syscall to execute while emitting a
record to the kernel audit ring buffer.  This is the safe way to test a filter
in production before switching to `ERRNO` or `KILL`.  The log appears in
`/var/log/audit/audit.log` (if `auditd` is running) or via `dmesg`.

**Crate usage:**
- `libseccomp::ScmpAction::Log` — maps to `SECCOMP_RET_LOG`; the kernel checks
  `/proc/sys/kernel/seccomp/actions_logged` to decide whether to actually write
  the record.
- `nix::unistd::getuid()` — called after filter load to trigger a logged
  `getuid(2)` entry in the audit ring.

---

### `seccomp_trap_sigsys` — [`src/bin/seccomp_trap_sigsys.rs`](src/bin/seccomp_trap_sigsys.rs)

**TLPI §63.5 — Catch blocked syscalls in a `SIGSYS` signal handler**

`SECCOMP_RET_TRAP` delivers `SIGSYS` to the calling thread instead of executing
the syscall.  The `siginfo_t` passed to the `SA_SIGINFO` handler contains:

| Field | Value |
|-------|-------|
| `si_signo` | `SIGSYS` (31) |
| `si_errno` | carries `si_syscall` (blocked syscall number) on Linux |
| `si_call_addr` | instruction pointer of the `syscall` instruction |
| `si_arch` | `AUDIT_ARCH_*` constant for the ABI that issued the call |

The handler can inspect these fields to implement a userspace emulator or a
diagnostic logger.  Because the handler must not allocate, all output is written
via direct `libc::write` to avoid re-entrancy through glibc stdio.

**Crate usage:**
- `libc::sigaction` / `libc::SA_SIGINFO` — installs the `extern "C"` handler with
  full `siginfo_t` pointer delivery; `nix::sys::signal` wraps this but requires a
  Rust closure, which is not safe for a raw signal handler used with seccomp TRAP.
- `ScmpAction::Trap` — maps to `SECCOMP_RET_TRAP`; blocked `getpid(2)` delivers
  `SIGSYS` carrying syscall number 39 (x86-64).
- `nix::unistd::getpid()` — called after filter load to trigger the trap; the
  `SIGSYS` handler runs instead of the syscall.
- Handler uses `libc::write` directly to stderr — async-signal-safe, no heap
  allocation, no glibc stdio buffering.

---

### `seccomp_control_open` — [`src/bin/seccomp_control_open.rs`](src/bin/seccomp_control_open.rs)

**TLPI §63.5 — Conditional filtering: block write-mode `open(2)` by inspecting `flags`**

Rather than blocking all `open(2)` calls, this filter inspects the `flags`
argument at the BPF level.  `O_ACCMODE` (0x3) masks the low two bits of `flags`
to distinguish read-only (`O_RDONLY = 0`), write-only (`O_WRONLY = 1`), and
read-write (`O_RDWR = 2`) opens.  Because libseccomp has no
`MaskedNotEqual` comparator, two separate rules are added: one for `O_WRONLY`
and one for `O_RDWR`.

**Syscall argument indices (x86-64):**

| Syscall | arg[0] | arg[1] | arg[2] |
|---------|--------|--------|--------|
| `open(2)` | `pathname` | `flags` | `mode` |
| `openat(2)` | `dirfd` | `pathname` | `flags` |

The `flags` argument shifts from index 1 (for `open`) to index 2 (for `openat`),
and both are filtered here.

**Crate usage:**
- `ScmpArgCompare::new(idx, ScmpCompareOp::MaskedEqual(mask), datum)` — compiles a
  BPF `BPF_ALU_AND` + `BPF_JEQ` sequence that evaluates `(arg[idx] & mask) == datum`.
- `libseccomp::ScmpCompareOp::MaskedEqual(o_accmode)` — the mask value is embedded
  in the comparator variant itself; the datum (`o_wronly` or `o_rdwr`) is the third
  argument to `ScmpArgCompare::new`.
- `filter.add_rule_conditional(action, sc, &[cmp])` — adds a rule that fires only
  when all comparators in the slice match; multiple rules for the same syscall are
  OR'd by the BPF JIT.
- `libc::O_ACCMODE`, `libc::O_WRONLY`, `libc::O_RDWR` — the flag constants; cast
  to `u64` because BPF operates on 64-bit values on 64-bit kernels.

---

### `seccomp_arg64` — [`src/bin/seccomp_arg64.rs`](src/bin/seccomp_arg64.rs)

**TLPI §63.5 — Exact 64-bit argument match: block `kill(2)` for `SIGKILL` only**

Demonstrates `ScmpCompareOp::Equal` (exact value match) rather than the masked
comparison used in `seccomp_control_open`.  The filter allows all `kill(2)` calls
except those where the signal argument is exactly `SIGKILL` (9), which return
`EPERM`.

`kill(pid_t pid, int sig)` — `sig` is argument index 1 (zero-indexed) on all
Linux calling conventions.  SIGKILL (9) is mandated by POSIX on all platforms.

**SIGTERM pre-installation:** a `SigIgn` handler for `SIGTERM` is installed before
the filter to ensure that `kill(getpid(), SIGTERM)` does not terminate the process
during the demonstration.

**Crate usage:**
- `nix::sys::signal::{SigAction, SigHandler, sigaction}` — installs `SIG_IGN` for
  `SIGTERM` before loading the seccomp filter; uses the safe nix API rather than
  raw `libc::signal(3)`.
- `ScmpCompareOp::Equal` (no mask argument) — compiles a BPF `BPF_JEQ` instruction
  that checks `arg[1] == SIGKILL`.
- `nix::sys::signal::kill(pid, Signal::SIGKILL)` — observed to return
  `Errno::EPERM` after filter load.
- `libc::SIGKILL` cast to `u64` — required because `ScmpArgCompare` accepts `u64`
  for portability across 32-bit and 64-bit argument widths.

---

### `seccomp_multiarch` — [`src/bin/seccomp_multiarch.rs`](src/bin/seccomp_multiarch.rs)

**TLPI §63.6 — Architecture-aware filter: covering both x86-64 and IA-32 ABIs**

On x86-64 Linux, the kernel can execute 32-bit (IA-32) binaries via
`CONFIG_IA32_EMULATION`.  A seccomp filter written only for x86-64 syscall numbers
does not apply to 32-bit `int 0x80` / `sysenter` syscalls — a known filter-bypass
vector.  The fix is to add `ScmpArch::X86` to the filter context so that the BPF
program covers both ABIs.

`ScmpSyscall::from_name_by_arch("getpid", ScmpArch::X86)` resolves to syscall
number 20 (the x86 `getpid` number), distinct from the x86-64 number 39.

**Why `libc::getpid()` and not `rustix::process::getpid()`?**
glibc caches the result of `getpid(2)` in thread-local storage and returns the
cached value on subsequent calls without issuing a syscall.  `rustix` may also
skip the real syscall.  To actually observe seccomp interception (the syscall
returning `EPERM`), the program must force a real kernel entry — achieved by
calling `unsafe { libc::getpid() }` which bypasses the cache and reaches the BPF
evaluator.

**Crate usage:**
- `ScmpFilterContext::add_arch(ScmpArch::X86)` — adds IA-32 syscall table entries
  to the same filter context; the call succeeds only when the kernel has
  `CONFIG_IA32_EMULATION` compiled in and is x86-64; otherwise returns `Err`
  (handled gracefully).
- `ScmpSyscall::from_name_by_arch("getpid", ScmpArch::X86)` — architecture-specific
  syscall number resolution; avoids hardcoding the number 20.
- `ScmpArch::Native` — the architecture the binary itself runs under; confirmed at
  runtime via `Debug` format.
- `rustix::process::getpid()` — used only for comparison to illustrate the caching
  difference.
- `unsafe { libc::getpid() }` — raw syscall path that seccomp actually intercepts.

---

### `seccomp_perf` — [`src/bin/seccomp_perf.rs`](src/bin/seccomp_perf.rs)

**TLPI §63.7 — Measure BPF filter overhead per syscall**

Seccomp adds latency to every syscall because the BPF JIT program must run in the
kernel on each entry.  This binary quantifies that overhead by measuring
`getppid(2)` latency before and after loading a filter with a non-trivial but
inert deny rule.

**Why `getppid` and not `getpid`?**
glibc caches `getpid(2)` in TLS (since glibc 2.3.4) and returns the cached value
without issuing a syscall.  `getppid(2)` is NOT cached, so every call reaches the
kernel and is intercepted by the BPF evaluator.

**Note on `criterion`:** standard benchmarking crates cannot be used here because
seccomp filters are irreversible once loaded.  The baseline measurement MUST happen
in the same process before `filter.load()`.  Splitting into a separate binary would
either not have the filter (for baseline) or always have it (for filtered) — the
two numbers would come from different processes and not be comparable.

**Crate usage:**
- `libseccomp::scmp_cmp!($arg0 == 0)` — convenience macro that expands to a
  `ScmpArgCompare::new(0, ScmpCompareOp::Equal, 0)` comparator; used to create a
  non-trivial BPF program that the JIT must compile even though the condition never
  fires during the benchmark.
- `nix::unistd::getppid()` — the benchmarked syscall; not VDSO-cached.
- `std::time::Instant` — nanosecond-resolution timing for the iteration loop.
- `u64::saturating_sub` — overhead computation; handles warm-cache runs where
  filtered latency measures lower than baseline (avoids underflow).

---

### `seccomp_launch` — [`src/bin/seccomp_launch.rs`](src/bin/seccomp_launch.rs)

**TLPI §63.5 — Install a minimal whitelist before exec'ing an untrusted child**

The canonical seccomp deployment pattern: fork a child, install a strict whitelist
inside the child before `execvp`, then exec the target binary.  The parent remains
unrestricted.  The whitelist uses `ScmpAction::KillProcess` as the default action
so any syscall not on the allow list kills the entire process group atomically.

The allowed set is deliberately minimal: `read`, `write`, `exit`, `exit_group`,
`brk`, `mmap`/`mmap2`, `munmap`, `fstat`/`fstat64`, `close`, `execve`.  This is
sufficient for a simple program that performs basic I/O but blocks any attempt at
file creation, network access, or privilege escalation.

**Crate usage:**
- `ScmpAction::KillProcess` — default action; on a blocked syscall the kernel sends
  `SIGSYS` and kills every thread in the process (not just the calling thread).
  Differs from `KillThread` which only kills the offending thread.
- `ScmpSyscall::from_name(name)` inside a loop — iterates the allowed name list;
  uses `if let Ok(sc)` to skip names that don't exist on the current architecture
  (e.g. `mmap2` and `fstat64` exist on 32-bit x86 but not on x86-64).
- `nix::unistd::fork()` / `nix::unistd::execvp()` — fork-exec pattern; the filter
  is loaded only in the child path so the parent's syscall set is unaffected.
- `nix::sys::wait::waitpid` — parent waits for child; if the child hits a blocked
  syscall, the kernel `KILL_PROCESS` action appears as a signal exit status.
- `std::ffi::CString` — converts `String` arguments to null-terminated C strings
  for `execvp`.

---

### `seccomp_user_notification` — [`src/bin/seccomp_user_notification.rs`](src/bin/seccomp_user_notification.rs)

**TLPI §63.6 — Supervisor intercepts syscalls via `SECCOMP_RET_USER_NOTIF`**

`SECCOMP_RET_USER_NOTIF` (Linux 5.0+, libseccomp 2.5+) enables a supervisor
process to answer syscalls on behalf of a supervised child.  When the BPF filter
returns `USER_NOTIF` for a syscall, the kernel suspends the calling thread and
delivers a notification on a special file descriptor.  The supervisor reads the
notification, inspects the syscall arguments, and replies with either `CONTINUE`
(let the syscall execute normally), `ERROR(n)` (return an error), or a spoofed
return value.

**Workflow:**
1. Child loads a filter with `ScmpAction::Notify` for `mkdir(2)`.
2. Child calls `filter.get_notify_fd()` to obtain the listener fd (requires
   libseccomp API level 6, i.e. libseccomp >= 2.5.0).
3. Child sends the raw `i32` fd to the parent via a pipe (4-byte little-endian).
4. Parent calls `ScmpNotifReq::receive(notify_fd)` — blocks until the child issues
   `mkdir(2)`, which the kernel routes to the notify fd.
5. Parent replies with `ScmpNotifResp::new_continue(req.id, flags)` — the child's
   `mkdir` call now executes normally.

**Crate usage:**
- `libseccomp::ScmpAction::Notify` — maps to `SECCOMP_RET_USER_NOTIF`; triggers
  the supervisor notification protocol instead of executing the syscall.
- `ScmpFilterContext::get_notify_fd()` — returns the `ScmpFd` (raw `i32`) listener
  fd; the fd is valid only while the filter is loaded and the process is alive.
- `ScmpNotifReq::receive(fd)` — blocking read; returns the `pid`, `id`, syscall
  number, and arguments of the intercepted call.
- `ScmpNotifResp::new_continue(id, flags)` — constructs a CONTINUE response; the
  `id` field must match the request to prevent TOCTOU races.
- `ScmpNotifRespFlags::empty()` — no special flags; `SECCOMP_USER_NOTIF_FLAG_CONTINUE`
  is the implicit action when `new_continue` is used.
- `nix::unistd::pipe()` — creates the `(read, write)` fd pair for fd transfer;
  `nix` returns typed `OwnedFd` values so `Drop` handles closing.
- `nix::unistd::fork()` — single-threaded fork before any filter is loaded;
  standard caution applies regarding mutex state.

---

### `dump_seccomp_filter` — [`src/bin/dump_seccomp_filter.rs`](src/bin/dump_seccomp_filter.rs)

**TLPI §63.8 — Retrieve and decode a seccomp BPF filter via `PTRACE_SECCOMP_GET_FILTER`**

`PTRACE_SECCOMP_GET_FILTER` (Linux 4.4+, request code `0x420c`) allows a ptracer
with `CAP_SYS_PTRACE` to extract the raw `sock_filter` BPF bytecode installed on a
tracee.  The request is called twice: once with a `NULL` data pointer to obtain the
instruction count, then again with a buffer to receive the bytes.

The binary decodes each 64-bit `{ code, jt, jf, k }` instruction and prints it in
a human-readable form, mapping the `BPF_RET` `k` value high-16-bit field back to
the seccomp action name (`ALLOW`, `ERRNO(n)`, `TRAP`, `LOG`, `KILL_PROCESS`, etc.).

**`PTRACE_SECCOMP_GET_FILTER` is absent from the `libc` crate** — defined as the
raw constant `0x420c` from `<linux/ptrace.h>`.

**BPF instruction encoding decoded here:**

| `code & 0x07` (class) | Instruction type |
|-----------------------|-----------------|
| `0x00` (`BPF_LD`) | Load accumulator from `seccomp_data` at offset `k` |
| `0x05` (`BPF_JMP`) | Conditional jump: `JEQ`, `JGT`, `JGE`, `JSET` |
| `0x06` (`BPF_RET`) | Return action: high 16 bits = action, low 16 bits = data |

**Return value action encoding (`k >> 16`):**

| Value | Action |
|-------|--------|
| `0x7fff` | `ALLOW` |
| `0x0000` | `KILL_THREAD` |
| `0x0005` | `ERRNO` |
| `0x0002` | `TRAP` |
| `0x7ffc` | `USER_NOTIF` |
| `0x7ffe` | `LOG` |

**Crate usage:**
- `nix::sys::ptrace::attach(pid)` / `ptrace::detach(pid, None)` — wraps
  `PTRACE_ATTACH` / `PTRACE_DETACH`; always detaches in the cleanup path even if
  `get_filter` returns an error.
- `nix::sys::wait::waitpid` — waits for the `SIGSTOP` delivered after
  `PTRACE_ATTACH`; the tracee is suspended until the ptracer issues `PTRACE_CONT`
  or `PTRACE_DETACH`.
- `unsafe { libc::ptrace(PTRACE_SECCOMP_GET_FILTER, pid, index as *mut c_void, data) }`
  — the request is not wrapped by `nix`; `addr` carries the filter index as a
  numeric value cast to `*mut c_void`; `data` is `NULL` for count-only or a
  `*mut SockFilter` buffer for retrieval.
- `#[repr(C)] struct SockFilter` — matches `struct sock_filter` layout exactly;
  `#[derive(Copy, Clone)]` required for `vec![default; n]` initialisation.
- `libc::pid_t` — used to parse the PID argument; `nix::unistd::Pid::from_raw`
  wraps it in a typed newtype for ptrace calls.

---

### `landlock_fs` — [`src/bin/landlock_fs.rs`](src/bin/landlock_fs.rs)

**TLPI §63.7 — Landlock v1 filesystem sandboxing**

Landlock (Linux 5.13+) is a **no-privilege** security sandbox: any process can
restrict its own filesystem access without `CAP_SYS_ADMIN` or `CAP_MAC_ADMIN`.
Rules are enforced by a `landlock_create_ruleset(2)` / `landlock_add_rule(2)` /
`landlock_restrict_self(2)` sequence.  The `landlock` crate wraps this in a
builder-pattern API.

**Three-step pattern:**
1. `Ruleset::default().handle_access(AccessFs::from_all(abi)).create()` — creates
   a ruleset fd declaring which access rights it governs.
2. `.add_rule(PathBeneath::new(PathFd::new(path), rights))` — grants `rights` on
   `path` and all files beneath it.  `PathFd` opens the directory with `O_PATH`
   to produce the fd passed to `landlock_add_rule(2)`.
3. `.restrict_self()` — calls `landlock_restrict_self(2)`; returns a `RestrictionStatus`
   indicating whether enforcement was full, partial (older kernel ABI), or absent.

After restriction, any access not explicitly granted returns `EACCES`.

**Access rights in ABI v1:**

| `AccessFs` variant | Allows |
|--------------------|--------|
| `AccessFs::from_read(abi)` | `read_file`, `read_dir`, `execute` |
| `AccessFs::from_all(abi)` | All v1 rights: read + write + make_* + remove_* + execute |

**Crate usage:**
- `landlock::ABI::V1` — selects the access-right set supported by Linux 5.13–5.18
  kernels; `from_all(abi)` / `from_read(abi)` automatically restrict the bitset to
  rights available in that ABI version.
- `landlock::PathFd::new("/usr")` — opens the directory with `O_PATH | O_CLOEXEC`;
  returns `Err` for non-existent paths (tested).
- `landlock::PathBeneath::new(fd, rights)` — wraps a `LANDLOCK_RULE_PATH_BENEATH`
  rule associating the fd with an access-rights bitset.
- `RulesetStatus::FullyEnforced` / `PartiallyEnforced` / `NotEnforced` — the crate
  compares the kernel's reported ABI level against the requested one at
  `restrict_self` time and chooses the appropriate variant.

---

### `landlock_net` — [`src/bin/landlock_net.rs`](src/bin/landlock_net.rs)

**TLPI §63.7 — Landlock v4 TCP bind/connect port restrictions (Linux 6.7+)**

Landlock ABI v4 (Linux 6.7) extends the LSM to TCP sockets.  Two new access
rights are available:

| `AccessNet` variant | Syscall blocked |
|---------------------|----------------|
| `AccessNet::BindTcp` | `bind(2)` on disallowed ports |
| `AccessNet::ConnectTcp` | `connect(2)` to disallowed ports |

The binary restricts itself to binding only on TCP port 8080, then verifies:
- `bind(:80)` → `EACCES` (not in the ruleset)
- `bind(:8080)` → succeeds or `EADDRINUSE` (port busy, but Landlock allowed it)

On kernels older than 6.7, `ABI::V4` degrades to `PartiallyEnforced` or
`NotEnforced` rather than failing the process.

**Crate usage:**
- `landlock::ABI::V4` — the ABI version that introduced network support.
- `AccessNet::from_all(abi)` — bitset of both `BindTcp` and `ConnectTcp` rights
  for v4.
- `landlock::NetPort::new(8080, AccessNet::BindTcp)` — creates a
  `LANDLOCK_RULE_NET_PORT` entry granting bind access on port 8080.
- `std::net::TcpListener::bind` — used to probe bind permission after restriction;
  `EACCES` from the OS is matched as `e.raw_os_error() == Some(libc::EACCES)`.

---

### `landlock_refer` — [`src/bin/landlock_refer.rs`](src/bin/landlock_refer.rs)

**TLPI §63.7 — Landlock v2 `LANDLOCK_ACCESS_FS_REFER`: cross-directory rename control**

`LANDLOCK_ACCESS_FS_REFER` was added in Landlock ABI v2 (Linux 5.19).  It controls
whether a process can rename or hard-link files across directory boundaries.
Without a `REFER` grant on **both** the source and destination directories, a
cross-directory `rename(2)` fails with:
- `EXDEV` — when the REFER right is absent on one or both endpoints (kernel's
  indication that the cross-device rename semantic cannot be satisfied within
  Landlock's rules).
- `EACCES` — when the destination directory is entirely absent from the ruleset.

**Behavior demonstrated:**
1. Same-directory rename within `/tmp` — succeeds (no cross-dir move).
2. Cross-directory rename between two separate `tempfile::TempDir` dirs under
   `/tmp` — both are under the `/tmp` rule which includes REFER; succeeds if kernel
   is v2-capable, returns `EXDEV`/`EACCES` on v1 enforcement.

`AccessFs::from_all(ABI::V2)` includes `AccessFs::Refer`, which `from_all(ABI::V1)`
does not.  The unit test verifies this subset relationship directly.

**Crate usage:**
- `landlock::ABI::V2` — the ABI version that introduced `AccessFs::Refer`.
- `AccessFs::Refer` — the specific right controlling cross-directory rename/link;
  tested via `all_v2.contains(AccessFs::Refer)`.
- `tempfile::TempDir` — both source and destination directories are created as
  OS-managed temp dirs under `/tmp` to ensure they fall within the `/tmp` rule.
- `PathFd::new("/tmp")` — grants all v2 rights including REFER on the entire `/tmp`
  subtree; this is what makes cross-dir renames within `/tmp` possible post-restriction.
- `PathFd::new("/usr")` with `AccessFs::from_read(abi)` — read-only grant on `/usr`
  to keep the dynamic linker functional after restriction.

---

## Testing

All binaries contain `#[cfg(test)]` unit tests.  Tests that construct but do not
`load()` a filter are safe to run without isolation.  Tests that permanently
restrict the process are `#[ignore]`-tagged with a `TLPI_ALLOW_DESTRUCTIVE=1`
guard.

```bash
# Safe unit tests (no filter loading, no restrict_self):
cargo nextest run -p seccomp

# Destructive tests (loads filters, applies Landlock, requires container):
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p seccomp --include-ignored
```

Test coverage highlights:

| Binary | What tests verify |
|--------|------------------|
| `seccomp_deny_open` | Filter construction, rule addition, unknown-syscall error path |
| `seccomp_logging` | `ScmpAction::Log` rule construction |
| `seccomp_trap_sigsys` | `ScmpAction::Trap` rule construction |
| `seccomp_control_open` | `MaskedEqual` comparator construction, `ScmpAction::Errno` equality |
| `seccomp_arg64` | `ScmpCompareOp::Equal` comparator, SIGKILL == 9 invariant |
| `seccomp_multiarch` | Multi-arch filter with x86 graceful failure on non-x86-64 hosts |
| `seccomp_perf` | `bench_getppid` timing, saturating arithmetic, arg parse fallback |
| `seccomp_launch` | `KillProcess` default action, allow-list rule construction |
| `seccomp_user_notification` | `ScmpAction::Notify` rule construction |
| `dump_seccomp_filter` | BPF instruction decode: `LD_ABS`, `RET ALLOW`, `RET ERRNO`, `JEQ`, `RET KILL` |
| `landlock_fs` | Ruleset creation, `from_read` subset invariant |
| `landlock_net` | Net ruleset creation with `ABI::V4` |
| `landlock_refer` | V2 extends V1 with `AccessFs::Refer`; `PathFd` error on nonexistent path |

---

## Security notes

- Seccomp filters are **irreversible**: once loaded, a process cannot remove or
  weaken the filter.  A stricter filter can be layered on top.
- `KILL_PROCESS` (Linux 4.14+) is preferred over `KILL_THREAD` for sandbox
  defaults because it prevents a multi-threaded process from continuing after one
  thread is killed.
- Landlock's `restrict_self()` applies to the calling thread and is inherited by
  all future children via `fork`/`clone`.  It cannot be removed once applied.
- The `PR_SET_NO_NEW_PRIVS` flag set by `filter.load()` prevents `execve` from
  gaining elevated privileges (setuid, file capabilities) after the filter is
  active.
- For multi-architecture deployments on x86-64, always add `ScmpArch::X86` to
  prevent IA-32 `int 0x80` syscall bypass (`seccomp_multiarch` demonstrates this).
