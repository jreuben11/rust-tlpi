# rust-tlpi — Claude Code Instructions

Rust ports of all example programs from "The Linux Programming Interface" (Kerrisk, 2010),
updated to cover Linux APIs through 6.x. Primary syscall layer is `rustix`; see `plan.md`
for full crate selection rationale and the per-directory implementation checklist.

---

## Common commands

```bash
cargo check --workspace                                          # fast compile check
cargo nextest run --workspace                                    # parallelised unit tests (preferred over cargo test)
cargo nextest run -p fileio                                      # single workspace member
cargo run -p fileio --bin copy -- src dst                       # run a specific binary
cargo clippy --workspace --all-targets --all-features -- -D warnings   # lints — all warnings are errors
cargo fmt --check                                                # formatting gate
just cov-html                                                    # coverage report (HTML) — uses exclusion list in justfile
just cov                                                         # coverage gate (CI) — exclusion list in justfile
```

Install tools if not present:
```bash
cargo install cargo-nextest cargo-llvm-cov cargo-deny cargo-machete
cargo install just
```

## Security and quality tooling

```bash
cargo deny check        # license compliance + CVE advisories (deny.toml config)
cargo machete           # unused dependency detection
```

## Quality gate — run before every commit

Always run in order. Never skip a step.

```bash
cargo fmt --check                                                # 1. formatting
cargo clippy --workspace --all-targets --all-features -- -D warnings   # 2. lints
cargo check --workspace                                          # 3. compile
cargo nextest run --workspace                                    # 4. all unit tests
just cov                                                         # 5. coverage gate — exclusion list lives in justfile
```

Convenience alias (runs all five steps):
```bash
just        # or: cargo check-all
```

Never commit with failing tests or clippy warnings. If a test must be skipped temporarily,
add `#[ignore = "<reason> — tracked in plan.md"]`.

## Post-merge / post-rebase gate — MANDATORY

After every `git merge`, `git rebase`, or conflict resolution, run the full quality gate
before committing or pushing. A clean rebase that breaks tests must be fixed first.

---

## Agent workflow

### Parallel development with git worktrees

Each chapter directory is implemented by a dedicated background agent in its own worktree:

```bash
git worktree add ../rust-tlpi-worktrees/<chapter> -b <chapter>
export CARGO_TARGET_DIR=/tmp/rust-tlpi-target-<chapter>
```

Batch sizing rules:
- **3–5 agents in parallel** is the comfortable ceiling
- Never exceed 6 — risks context thrash and merge conflicts on `plan.md` / `Cargo.toml`
- Any chapter that adds to `tlpi_common` must land and merge to `main` before dependent
  chapters start — sequence these, don't parallelize them
- `[A]`-tagged chapters (namespaces, cgroups, cap, seccomp) should run one at a time to
  avoid isolation environment conflicts

### Iterative TDD with /loop

Use `/loop` for chapters with non-trivial logic: `signals`, `threads`, `namespaces`,
`seccomp`, `procexec`, `sockets`. Each iteration:
1. Write or extend one binary
2. Run `cargo nextest run -p <member>`
3. Fix all failures before moving to the next binary

Simple chapters (`fileio`, `files`, `dirs_links`, `time`, `sysinfo`) don't need `/loop` —
a single-shot agent is fine.

### Status updates

At each meaningful step, report in one sentence:
- Which binary was just written
- Whether `cargo check` / `cargo nextest` passed
- Which `plan.md` checklist item was just ticked off

### Commit and checklist discipline

On **every commit** and **before context compaction**:
1. Check off completed `[ ]` items as `[x]` in the **Implementation Checklist** in `plan.md`
2. Commit `plan.md` together with the implementation files — never in a separate commit
3. Never mark `[x]` for a file that is not present on disk

### Resuming after compaction

After a context compaction event, before doing any work:
1. Read `plan.md` — the checklist is the source of truth for where work stopped
2. Run `cargo check --workspace` to confirm build state
3. Continue from the first unchecked `[ ]` item in the relevant chapter section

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

## Rust best practices

### Error handling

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

### Crate priority for syscalls

Always prefer in this order:
1. **`rustix`** — safe low-level syscalls; covers ~70% of TLPI topics
2. **`nix`** — for what rustix lacks (SysV IPC, POSIX mqueues, named semaphores, fanotify, user DB, `dup2` to specific fds, `truncate` by path)
3. **`libc`** — escape hatch only for things neither rustix nor nix provide (e.g. `localtime_r`/`strftime` for time formatting, `_exit()` after fork)

Do not reach for `libc` when rustix or nix already wraps the call. Check `nix` features — many functions require a feature flag (e.g. `dup2` needs `features = ["fs"]`).

#### nix 0.29 API coverage — what IS and IS NOT wrapped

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
- SysV `msgrcv`/`msgsnd`/`msgget` — nix wraps POSIX mqueues (different API), not SysV IPC
- `sigaction` query-only (null newact) — nix always installs; use raw libc for query-only
- `__errno_location()` — direct errno save/restore in signal handlers
- `clone3(2)` with `clone_args` — not in any stable Rust crate (use `libc::syscall(SYS_clone3)`)
- `process_madvise(2)` — Linux 5.10+; not in rustix/nix (use `libc::syscall`)

**io-uring crate constraint:**
`io_uring::Submitter::register_buffers` takes `&[libc::iovec]` — cannot use `std::io::IoSliceMut`.
This is a hard constraint from the io-uring crate's public API.

#### nix 0.29 Epoll API pitfall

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

### Safety and `unsafe`

- `unsafe` blocks must have a comment on the immediately preceding line explaining the
  invariant that makes the block safe.
- Never use `unsafe` to silence a compiler error — investigate first.
- Keep `unsafe` surface as small as possible; extract to a named function with a safety doc.
- Edition 2024 makes `unsafe_op_in_unsafe_fn` a hard error — every operation inside an `unsafe fn` that is itself unsafe must be in an explicit `unsafe {}` block.

### Comments

#### TLPI binary documentation style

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

#### General library/utility code

Write comments only when the *why* is non-obvious.  One short line maximum.  Do not
use multi-line comment blocks in non-binary code.

Good:
```rust
// O_CLOEXEC avoids a race between open() and execve() in multi-threaded code.
let fd = rustix::fs::open(path, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
```

### libc usage gate

Before adding any new `libc::` call or `CString` construction, consult `c_interop.md`:

1. If the call is already covered by a rustix/nix replacement → use the replacement.
2. If the call is listed as ✗ Keep → use libc and add a `// §N` reference comment.
3. If the call is not yet documented → add a new section to `c_interop.md` before landing.

Never add `libc` calls silently.  The document is the audit trail.

### Formatting

- `cargo fmt` with default settings. Max line length 100 (`rustfmt.toml`: `max_width = 100`).
- Import groups in order: std → external crates → crate-local, separated by blank lines.

### Clippy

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

## Testing conventions

### Test organisation

```
<member>/
  src/
    bin/
      seek_io.rs
      seek_io/
        tests.rs      # unit tests for seek_io (same crate, submodule)
  tests/
    seek_io.rs        # integration tests (separate binary)
```

### Unit tests

- Place in `#[cfg(test)]` module at the bottom of each file, or in a `tests.rs` submodule.
- Use `#[rstest]` for parameterised cases — avoid copy-pasting test bodies.
- Test function names: `test_<unit>_<scenario>_<expected_outcome>`.
- Mock I/O boundaries with `mockall` `#[automock]` traits (gated behind `#[cfg(test)]`).

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(0, "expected")]
    fn test_seek_io_offset_zero_reads_from_start(#[case] offset: i64, #[case] expected: &str) {
        // ...
    }
}
```

### Integration tests

- Place in `tests/` within each workspace member.
- Name the file after the binary being tested.
- Use `tempfile` crate for any filesystem interaction.

### Destructive tests

Tests that touch the real filesystem, processes, mounts, or IPC must be `#[ignore]` by
default and check `TLPI_ALLOW_DESTRUCTIVE` at runtime:

```rust
#[test]
#[ignore = "requires isolated container; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_mount_bind() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a container"
    );
}
```

Run destructive tests explicitly:
```bash
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run --workspace --include-ignored
```

### Temp files

Every test that creates files must use the `tempfile` crate. Never hardcode `/tmp` paths.

```rust
let dir = tempfile::tempdir()?;
let path = dir.path().join("testfile");
```

### Property-based tests

For parsing code or syscall argument validation, add `proptest` targets:

- Property tests live in a separate `mod prop_tests` inside the existing `#[cfg(test)]`
  section — do not create a new file.
- Add `proptest` to `[dev-dependencies]` only, never `[dependencies]`.
- Do not use `#[tokio::test]` with proptest (proptest runs sync).
- Use `prop_assert_eq!` with explicit positional format args (not Rust 2021 captured vars):
  `prop_assert_eq!(a, b, "msg {} {}", var1, var2)`.

### Coverage target

Minimum **80% line coverage** per crate, measured with `cargo-llvm-cov`.

```bash
just cov-html   # view report (HTML)
just cov        # gate — exclusion list in justfile
```

Coverage exclusions and why:
- `daemon.rs` — calls `fork()`/`_exit()`; the child/parent split cannot be covered in unit tests
- `error.rs` — calls `process::exit(1)`; unreachable-after-call paths cannot be covered
- `ename.rs` — thin wrapper around `nix::errno::Errno::from_raw`; nix's internal errno match table is inlined by the compiler and its unvisited arms are attributed to our file, making the coverage number meaningless
- `time.rs` — same issue: `rustix::time::clock_gettime` inlines into our file, plus the `localtime_r` failure path is impossible to trigger in a unit test
- `demo_sched_fifo.rs` — requires `CAP_SYS_NICE`/`RLIMIT_RTPRIO` + fork + CPU burn; untestable in standard CI
- `rlimit_nproc.rs` — modifies `RLIMIT_NPROC` and forks in a loop until EAGAIN; destructive to process table
- `rusage_wait.rs` — forks + burns 3 s of CPU + sigsuspend; child/parent split and 3 s wall time make it unsuitable for unit CI
- `simple_pipe.rs` — forks; child process branch cannot be captured by `llvm-cov` when binary is run as a subprocess in tests
- `change_case.rs` — forks bidirectional pipes; child process branch uncoverable for the same reason
- `pipe_sync.rs` — forks multiple sleeping children; test is `#[ignore]` (takes seconds per child)
- `fifo_seqnum_server.rs` / `fifo_seqnum_client.rs` — require a long-running server; tests are `#[ignore]`
- `demo_sigio.rs` — requires `O_ASYNC` on a real terminal; test is `#[ignore]`
- `epoll_flags_fork.rs` — forks multiple children; child branches uncoverable as subprocess
- `multithread_epoll_wait.rs` — sleeps 4 s total (2+2); test is `#[ignore]`
- `select_mq.rs` — requires SysV message queues created externally; test is `#[ignore]`
- `catch_SIGHUP.rs`, `disc_SIGHUP.rs`, `handling_SIGTSTP.rs`, `job_mon.rs`, `orphaned_pgrp_SIGHUP.rs`, `t_setsid.rs` — job-control demos requiring an interactive terminal/session leader
- `sig_sender.rs`, `t_sigqueue.rs` — `[C]`-tagged; require an external target PID as CLI arg
- `sig_speed_sigsuspend.rs` — forks + benchmarks signal round-trip latency; child branch uncoverable
- `demo_SIGFPE.rs` — calls `libc::_exit(0)` inside the signal handler; subprocess coverage terminates at `_exit`
- `pidfd_send_signal.rs` — `[C]`-tagged; sends signal to an external PID
- `closeonexec.rs`, `t_execve.rs` — exec-dependent; child process after `execve` replaces the instrumented image
- `i_fcntl_locking.rs`, `t_flock.rs`, `create_pid_file.rs` — two-process locking demos; the second process is not instrumented
- `direct_read.rs` — requires `O_DIRECT` + page-aligned buffers; not reliably set up in CI
- `chiflag.rs` — requires `CAP_LINUX_IMMUTABLE` capability
- `t_chown.rs` — requires privilege or matching UID to change ownership
- `self_pipe.rs` — requires `O_ASYNC` / `SIGIO` on a real terminal fd
- `modify_env.rs`, `t_getenv.rs`, `t_getopt.rs` — thin demos with no testable logic beyond happy-path main()
- `is_seqnum_sv.rs`, `is_seqnum_v2_sv.rs`, `is_echo_sv.rs`, `is_echo_v2_sv.rs`, `id_echo_sv.rs`, `ud_ucase_sv.rs`, `us_xfr_sv.rs`, `us_xfr_v2_sv.rs`, `i6d_ucase_sv.rs` — server binaries that loop indefinitely waiting for clients; tests use them via `spawn()`/`kill()` so only the client-side is instrumented
- `dnotify.rs` — `[C]`-tagged; only the usage-error path is tested (requires real directory args + SIGIO delivery)
- `fanotify_basic.rs`, `fanotify_pidfd.rs`, `fanotify_errors.rs`, `fanotify_rename.rs` — require `CAP_SYS_ADMIN`; tests are `#[ignore]`

---

## Guardrail categories (from plan.md)

- `[A]` — requires container/namespace isolation; gate with `TLPI_ALLOW_DESTRUCTIVE=1`
- `[B]` — must use `tempfile` crate; never accept bare paths from the user
- `[C]` — signal/process operations; require explicit PID/signal as CLI arg
- `[D]` — POSIX IPC objects; prefix names with `/tlpi-test-{pid}-` to avoid collisions

---

## Binary naming

Each binary name matches the C source basename exactly. Defined in `Cargo.toml`:

```toml
[[bin]]
name = "seek_io"
path = "src/bin/seek_io.rs"
```

---

## Workspace structure

```
rust-tlpi/
  Cargo.toml              # workspace root — lists all members
  Cargo.lock              # committed (application workspace)
  .cargo/config.toml      # thin aliases delegating to just
  justfile                # quality-gate recipes + coverage exclusion list
  tlpi_common/            # shared utility crate
    Cargo.toml
    src/lib.rs
  fileio/
    Cargo.toml
    src/bin/
      copy.rs
      seek_io.rs
  ...
```

Each member uses `edition.workspace = true` (resolves to `"2024"`) and inherits deps + lints from the workspace root.

---

## Crate selection quick reference

| Need | Crate |
|---|---|
| Syscalls (fs, net, mm, process, event, time, io_uring, mount, ...) | `rustix` |
| SysV IPC, POSIX mqueues, named semaphores, fanotify, user DB | `nix` |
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

---

## PR checklist

```
[ ] cargo fmt --check passes
[ ] cargo clippy --workspace --all-targets --all-features -- -D warnings passes
[ ] cargo nextest run --workspace passes (zero failures)
[ ] just cov passes (exclusion list in justfile)
[ ] No todo!() or unimplemented!() left in non-stub code
[ ] No #[ignore] without a reason comment and plan.md tracking item
[ ] plan.md checklist items checked off for work done in this PR
[ ] CLAUDE.md updated if a new safety invariant or pitfall was discovered
[ ] Destructive examples tagged [A]/[B]/[C]/[D] and guarded appropriately
```

---

## Self-optimisation instructions

**Before starting work**, check memory and project context for accumulated pitfalls.
Apply them immediately — do not rediscover known issues.

**After completing each chapter directory**, before opening a PR:

1. **Update `plan.md`**: check off completed items `[x]`. Add any sub-tasks discovered.

2. **Update `CLAUDE.md`** when you discover:
   - A new safety invariant for a category of examples
   - A Rust anti-pattern that caused test failures or clippy errors
   - A crate API gotcha found from compiler errors
   Do not add anything derivable from reading the code.

3. **Commit both files together** with the implementation commit.

**Recording design decisions**: when picking one crate over another or modelling something
non-obviously, record it in `plan.md` under the relevant directory section as a short note:
*decision*, *alternatives considered*, *reason*.

---

## End-of-chapter introspective review

Run this after completing each chapter directory before moving to the next.

### Code improvement signals
- **Gratuitous clones**: search for `.clone()` on large types in example binaries.
- **`// TODO` / `// FIXME`**: `grep -rn 'TODO\|FIXME' .` — fix easy ones, track the rest.
- **Stub methods**: `grep -rn 'todo!\|unimplemented!' .` — none should remain outside `[A]` gated examples.
- **Unused error variants**: every `thiserror` enum variant must have at least one call site.

### Test quality audit
- Are tests asserting outcomes or implementation details?
- Every `#[ignore]` must have a reason and a plan.md tracking item.
- Run `cargo llvm-cov nextest -p <member> --html` and check error-path coverage.

### Codebase hygiene
```bash
cargo machete            # remove unused deps
cargo deny check         # CVE + license check
cargo clippy --workspace --all-targets --all-features -- -W clippy::perf -D warnings
```

### Plan sync
- Does the `plan.md` checklist accurately reflect what is on disk?
- Are any `[ ]` items actually complete? Check off `[x]` and commit.
