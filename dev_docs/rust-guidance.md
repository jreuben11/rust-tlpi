# Rust Guidance — rust-tlpi

Rust-specific rules, idioms, crate selection, and API gotchas for this project.

---

## Idiomatic Rust

Write code that leverages Rust's type system and idioms — not a literal transliteration of C.

### Prefer iterators over index loops

```rust
// Bad (C-style)
let mut i = 0;
while i < buf.len() { process(buf[i]); i += 1; }

// Good
buf.iter().for_each(|b| process(*b));
for b in &buf { process(*b); }
```

### Use `if let` / `while let` / `match` over boolean checks

```rust
// Bad
if result.is_some() { use(result.unwrap()); }

// Good
if let Some(val) = result { use(val); }
```

### Newtype wrappers for clarity

Wrap raw `i32`/`u32` values that represent distinct concepts (file descriptors, UIDs, PIDs)
in newtypes when passing them across function boundaries.

### Leverage `From`/`Into` and `Display`

Implement `std::fmt::Display` for any type printed by the user.  Use `From<T>` to convert
between error or value types rather than `.map_err(|_| ...)` chains.

### Closures and functional chains

Prefer `.map()`, `.filter()`, `.flat_map()`, `.fold()`, and `.collect()` over manual loops
when the intent is a data transformation.

### Avoid unnecessary mutation

Declare bindings `let` (immutable) unless mutation is required.  Prefer `let x = expr`
over `let mut x = Default::default(); x = expr;`.

### Use `?` pervasively — never panic in non-test code

Every fallible call must propagate via `?`.  Never call `.unwrap()` or `.expect()` outside
`#[cfg(test)]` or `main()` that already returns `Result`.

### Struct methods over free functions

When a function logically belongs to a type, make it a method on that type.  Reserve free
functions for genuinely standalone operations.

### Traits for polymorphism

Use trait objects (`dyn Trait`) or generics (`T: Trait`) instead of `if`-chains on type
tags or manual vtable simulation.

---

## Error handling

- **Library crates** (`tlpi_common`, per-chapter crates): use `thiserror` with typed error
  enums. Never use `anyhow` in library crates.
- **Binary crates** (individual `src/bin/*.rs` programs): use `anyhow` for top-level
  propagation in `main()`.
- Never use `.unwrap()` or `.expect()` in non-test code. Use `?` propagation.
- In `main()`, prefer:

```rust
fn main() -> anyhow::Result<()> {
    run()?;
    Ok(())
}
```

Or for programs that need a specific exit code:

```rust
fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
```

- Map `rustix` errors with `?`; they implement `std::error::Error` directly.

---

## Crate priority for syscalls

Always prefer in this order:
1. **`rustix`** — safe low-level syscalls; covers ~70% of TLPI topics
2. **`nix`** — for what rustix lacks (POSIX mqueues, named semaphores, fanotify, user DB, `dup2` to specific fds, `truncate` by path) — **NOT SysV IPC** (see below)
3. **`libc`** — escape hatch only for things neither rustix nor nix provide (e.g. `localtime_r`/`strftime` for time formatting, `_exit()` after fork)

Do not reach for `libc` when rustix or nix already wraps the call. Check `nix` features — many functions require a feature flag (e.g. `dup2` needs `features = ["fs"]`).

### nix 0.29 API coverage — what IS and IS NOT wrapped

**Available in nix 0.29 (use instead of libc):**
- `nix::unistd::pause()` — wraps `pause(2)`
- `nix::unistd::alarm::set(secs: u32) -> Option<u32>` — wraps `alarm(2)`, returns previous alarm
- `nix::unistd::getpid()`, `getpgrp()`, `getppid()` — typed `Pid` return
- `nix::sys::signal::raise(Signal)` — wraps `raise(3)`
- `nix::sys::signal::SigHandler::SigDfl` / `SigIgn` — use with `SigAction` instead of `libc::signal(sig, SIG_DFL)`
- `nix::sched::sched_setaffinity/sched_getaffinity/sched_yield` — CPU affinity
- `nix::unistd::fpathconf(fd, PathconfVar)` — path config limits
- `nix::time::clock_nanosleep(ClockId, flags, &TimeSpec)` — high-resolution sleep
- `nix::sys::signal::SigSet::suspend()` — atomic sigsuspend

**NOT in nix 0.29 (keep libc):**
- `getaddrinfo` / `freeaddrinfo` — address resolution; no nix wrapper
- `syslog` / `openlog` / `closelog` — syslog API; no nix wrapper
- `sched_setscheduler` / `sched_getscheduler` / `sched_param` — scheduling policy; nix only wraps affinity
- `sigwaitinfo` — no nix wrapper
- `O_ASYNC` / `F_SETOWN` fcntl — signal-driven I/O flags; not in rustix or nix
- **SysV IPC** (`ftok`, `msgget`/`msgsnd`/`msgrcv`/`msgctl`, `semget`/`semop`/`semctl`, `shmget`/`shmat`/`shmdt`/`shmctl`) — **absent from nix 0.29–0.31** (confirmed by inspecting Cargo.toml of all three versions); no maintained third-party crate covers the full suite; use `libc` throughout `svipc/`, `svmsg/`, `svsem/`, `svshm/`
- `sigaction` query-only (null newact) — nix always installs; use raw libc for query-only
- **POSIX named semaphores** (`sem_open`, `sem_wait`, `sem_post`, etc.) — absent from nix 0.29; use `libc` throughout `psem/`
- **`mq_notify`** — absent from nix 0.29 `mqueue` module; use `libc::mq_notify` with manual `libc::sigevent`
- **`SIGEV_THREAD`** — nix `SigevNotify` has no `SigevThread` variant; use a custom `#[repr(C)] struct SigeventThread` matching the glibc/kernel x86_64 layout
- **`libc::sigval`** on Linux/glibc — defined as a struct with only `sival_ptr: *mut c_void` (NOT a union with `sival_int`); to pass an `i32`, write `sigval { sival_ptr: mqd as usize as *mut c_void }` and read back with `sival_ptr as i32`
- **`SEM_FAILED`** on Linux/glibc — is `NULL` (`(sem_t*)0`), NOT `(sem_t*)-1`; the libc crate does not define it for Linux; compare with `sem.is_null()` or `std::ptr::null_mut()`
- **`rustix::shm::OFlags`** — distinct from `rustix::fs::OFlags`; `rustix::shm::open` requires `rustix::shm::OFlags` specifically
- `__errno_location()` — direct errno save/restore in signal handlers
- `clone3(2)` with `clone_args` — not in any stable Rust crate (use `libc::syscall(SYS_clone3)`)
- `process_madvise(2)` — Linux 5.10+; not in rustix/nix (use `libc::syscall`)
- **fanotify `FAN_FS_ERROR` / `FAN_RENAME` init flags** — nix 0.29 `InitFlags` omits `FAN_REPORT_FID`, `FAN_REPORT_DIR_FID`, and `FAN_REPORT_NAME`; use `InitFlags::from_bits_retain(libc::FAN_REPORT_FID | ...)`. `FAN_RENAME` specifically requires all three (`FAN_REPORT_FID | FAN_REPORT_DIR_FID | FAN_REPORT_NAME`) — the kernel returns `EINVAL` if `FAN_REPORT_NAME` is absent.
- **`FAN_RENAME` requires `FAN_MARK_FILESYSTEM`** — Linux 6.x enforces that `FAN_RENAME` may only be used with `FAN_MARK_FILESYSTEM`, not `FAN_MARK_MOUNT`; `fanotify_mark` returns `EINVAL` otherwise. `FAN_RENAME` is also mutually exclusive with `FAN_MOVED_FROM` / `FAN_MOVED_TO` in the same mark.
- **`FAN_FS_ERROR` integration test uses `-n 0`** — real filesystem-error events never occur in a container; the test can only verify that `fanotify_init` + `fanotify_mark` succeed (use `-n 0` to exit immediately without blocking on `read_events`).
- **fanotify on overlayfs** — Docker's default storage driver (overlayfs) does not support `FAN_FS_ERROR` or `FAN_RENAME` marks; the `fanotify_mark` call returns `EOPNOTSUPP`. Tests must pass a tmpfs path (e.g. `/dev/shm`) as the mount point, not `/tmp` or `/`.

**io-uring crate constraint:**
`io_uring::Submitter::register_buffers` takes `&[libc::iovec]` — cannot use `std::io::IoSliceMut`.
This is a hard constraint from the io-uring crate's public API.

### nix 0.29 Epoll API pitfall

`nix::sys::epoll::Epoll::wait` takes `&mut [EpollEvent]` (a slice) and uses `events.len()` as
`maxevents`. Passing an empty `Vec` (len=0) causes EINVAL, even if capacity > 0. Always pass a
pre-initialized buffer:

```rust
// Correct: array with MAX_EVENTS elements
let mut events = [EpollEvent::empty(); MAX_EVENTS];
let n = ep.wait(&mut events, EpollTimeout::NONE)?;
for ev in &events[..n] { ... }

// Wrong: empty Vec (len=0 → EINVAL even if capacity=MAX_EVENTS)
let mut events = Vec::with_capacity(MAX_EVENTS);
ep.wait(&mut events, EpollTimeout::NONE)?;  // EINVAL!
```

`Epoll::wait` also returns `Result<usize>` (the number of ready events), not `Result<()>`.

---

## Safety and `unsafe`

- `unsafe` blocks must have a comment on the immediately preceding line explaining the
  invariant that makes the block safe.
- Never use `unsafe` to silence a compiler error — investigate first.
- Keep `unsafe` surface as small as possible; extract to a named function with a safety doc.
- Edition 2024 makes `unsafe_op_in_unsafe_fn` a hard error — every operation inside an `unsafe fn` that is itself unsafe must be in an explicit `unsafe {}` block.

---

## Comments

### TLPI binary documentation style

Every `src/bin/*.rs` file must have a `//!` doc comment block at the top:

```rust
//! TLPI §N.M — <one-line description of what the example demonstrates>.
//!
//! <2–5 sentences explaining the Linux concept, the key syscall(s) shown,
//! any non-obvious kernel behaviour, and the pedagogical point of the example.>
//!
//! Usage: `<binary-name>` <args>
```

Within the function body, add a comment above each non-trivial syscall explaining
**why** it is called that way — the kernel invariant, the ordering constraint, or the
safety condition that a reader might not know.  Keep each inline comment to 1–2 lines.
Do not narrate what the code does; explain the Linux behaviour it relies on.

### General library/utility code

Write comments only when the *why* is non-obvious.  One short line maximum.  Do not
use multi-line comment blocks in non-binary code.

Good:
```rust
// O_CLOEXEC avoids a race between open() and execve() in multi-threaded code.
let fd = rustix::fs::open(path, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
```

---

## libc usage gate

Before adding any new `libc::` call or `CString` construction, consult `c_interop.md`:

1. If the call is already covered by a rustix/nix replacement → use the replacement.
2. If the call is listed as ✗ Keep → use libc and add a `// §N` reference comment.
3. If the call is not yet documented → add a new section to `c_interop.md` before landing.

Never add `libc` calls silently.  The document is the audit trail.

---

## Formatting

- `cargo fmt` with default settings. Max line length 100 (`rustfmt.toml`: `max_width = 100`).
- Import groups in order: std → external crates → crate-local, separated by blank lines.

---

## Clippy

All warnings are errors (`-D warnings`). Do not `#[allow(...)]` without an inline comment
explaining why the lint is a false positive in this specific case.

Workspace-level lints (already in root `Cargo.toml`):
```toml
[workspace.lints.clippy]
pedantic = "warn"
nursery  = "warn"
```

Edition 2024 notes:
- `unsafe_op_in_unsafe_fn` is a **hard error** by default — no `#[allow]` needed, no workspace lint needed; just write correct `unsafe fn` bodies.
- `gen` is a reserved keyword — do not use it as an identifier.
- Temporary lifetimes are shorter in 2024; patterns like `let x = &temp().field` that compiled in 2021 may not compile now.

---

## Crate selection quick reference

| Need | Crate |
|---|---|
| Syscalls (fs, net, mm, process, event, time, io_uring, mount, ...) | `rustix` |
| POSIX mqueues, named semaphores, fanotify, user DB | `nix` |
| SysV IPC (`ftok`, msg/sem/shm full suite) | `libc` — nix 0.29–0.31 has no SysV IPC |
| Linux capabilities | `caps` |
| Seccomp filters | `libseccomp` |
| Landlock LSM | `landlock` |
| io_uring (ergonomic) | `io-uring` |
| POSIX ACLs | `posix-acl` |
| dlopen / dlsym / dlclose | `libloading` |
| ELF parsing (symbols, .dynamic, versioning) | `elf` |
| GNU symbol version tables | `metagoblin` |
| cgroups v1+v2 | `cgroups-rs` or `std::fs` |
| Typed errors in lib crates | `thiserror` (workspace dep) |
| Error propagation in binaries | `anyhow` (workspace dep) |
| Parameterised tests | `rstest` (workspace dev-dep) |
| Property-based tests | `proptest` (workspace dev-dep) |
| Temp files/dirs in tests | `tempfile` (workspace dev-dep) |
| Anything else | `libc` (escape hatch) |

---

## rust-analyzer

No special configuration needed beyond a standard workspace. Open the IDE at `rust-tlpi/`
(not the parent `tlpi-dist/`) so rust-analyzer roots at the workspace `Cargo.toml`.

Recommended VS Code settings (`.vscode/settings.json`):
```json
{
  "rust-analyzer.cargo.features": "all",
  "rust-analyzer.check.command": "clippy",
  "rust-analyzer.check.extraArgs": ["--", "-D", "warnings"],
  "editor.formatOnSave": true,
  "[rust]": { "editor.defaultFormatter": "rust-lang.rust-analyzer" }
}
```
