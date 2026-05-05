# Build and Test Infrastructure — rust-tlpi

Detailed technical explanation of the workspace `Cargo.toml`, member `Cargo.toml` patterns,
`Cargo.lock`, `rustfmt.toml`, `deny.toml`, `.cargo/config.toml`, `justfile`,
`.config/nextest.toml`, `coverage-excludes.txt`, `Dockerfile`, and `.devcontainer/`.

---

## Workspace `Cargo.toml`

### `[workspace]` — member registration

```toml
[workspace]
members = [
    "tlpi_common",
    "fileio",
    ...
    "shlibs/libmod1",
    "shlibs/libmod2",
    ...
]
resolver = "2"
```

**`members`** lists every Cargo package that belongs to the workspace. Each entry is a
path relative to the workspace root; Cargo reads that directory's own `Cargo.toml`. A
workspace shares a single `Cargo.lock` and a single `target/` directory, so all members
are compiled together and deduplication of dependencies is global.

**Nested members** (`shlibs/libmod1`, `shlibs/libmod2`) are fully separate Cargo packages
that happen to live inside a sub-directory of another member. They are listed explicitly
because Cargo does not auto-discover nested workspace members — they must be named here.

**`resolver = "2"`** activates the feature resolver introduced in Rust 1.51. The v2 resolver
deduplicates features per-target (normal vs dev vs build dependencies) rather than
unioning them globally. Practically: `dev-dependencies` features never leak into the
production build, and platform-specific features are gated correctly. This is the
recommended resolver for all new workspaces.

### `[workspace.package]` — inherited package fields

```toml
[workspace.package]
edition = "2024"
```

Sets the Rust edition for the entire workspace. Member packages that declare
`edition.workspace = true` (dot notation for workspace inheritance) resolve to `"2024"`.
Edition 2024 brings: `unsafe_op_in_unsafe_fn` as a hard error, shorter temporary
lifetimes, `gen` as a reserved keyword, and various other ergonomic improvements.

### `[workspace.dependencies]` — centralised version management

Every dependency listed here is the single authoritative version for the workspace. Member
crates reference them with `{ workspace = true }` and cannot accidentally use a different
version. Descriptions of each:

| Crate | Version | Purpose |
|---|---|---|
| `rustix` | `1` | Safe, typed Rust wrappers around Linux syscalls via inline assembly. Covers ~70% of TLPI topics: fs, process, net, mm, event, time, io_uring, mount. Returns typed `OwnedFd` / `Result<T, Errno>` rather than raw `i32`. |
| `nix` | `0.29` | POSIX API wrappers for what rustix lacks: POSIX mqueues, fanotify, epoll, named semaphores wrapper gap, user DB (`getpwnam` etc.), `dup2` to a specific fd, `truncate` by path. See feature list below. |
| `caps` | `0.5` | Linux capability manipulation — `cap_get_proc`, `cap_set_proc`, file capabilities. Wraps `libcap`. |
| `libseccomp` | `0.3` | Bindings to libseccomp for building and loading BPF seccomp filters (`SECCOMP_RET_ALLOW`, `SECCOMP_RET_ERRNO`, `SECCOMP_RET_TRAP`, `SECCOMP_RET_LOG`, etc.). |
| `landlock` | `0.4` | Safe bindings to the Landlock LSM (Linux 5.13+): restrict a process's access to the filesystem and network at runtime without root. |
| `io-uring` | `0.7` | Ergonomic bindings to Linux io_uring: submission queue, completion queue, registered buffers/files. Does not own a runtime — you drive the SQ/CQ yourself. |
| `posix-acl` | `1` | POSIX ACL manipulation via `acl_get_file`, `acl_set_file`, `acl_get_entry`, etc. Wraps `libacl`. |
| `libloading` | `0.9` | Safe wrapper around `dlopen` / `dlsym` / `dlclose`. Returns `Library` and `Symbol<T>` handles with proper lifetime tracking. |
| `elf` | `0.8` | Zero-copy ELF file parser (sections, symbols, `.dynamic`, relocations). Operates on a `&[u8]` slice; no heap allocation per-section. |
| `metagoblin` | `0.10` | GNU symbol version table parser — reads `.gnu.version`, `.gnu.version_r`, `.gnu.version_d` sections to resolve `symbol@GLIBC_2.17` versioned imports. Complements `elf` for versioned-symbol examples. |
| `cgroups-rs` | `0.5` | Programmatic cgroup v1 and v2 management: create hierarchies, set `pids.max`, `memory.limit_in_bytes`, `freezer.state`, etc. via `/sys/fs/cgroup` pseudo-filesystem. |
| `libc` | `0.2` | Raw C FFI bindings: `libc::c_int`, `libc::sigset_t`, `libc::waitpid`, SysV IPC (`semget`/`msgget`/`shmget`), POSIX named semaphores (`sem_open`/`sem_post`), `mq_notify`, `sigwaitinfo`, `sched_setscheduler`, and other APIs not covered by rustix or nix. Last-resort escape hatch. |
| `tempfile` | `3` | Safe temporary file and directory creation. `TempDir` and `NamedTempFile` auto-delete on drop; `NamedTempFile::into_parts` disarms auto-delete when needed. Used in tests to avoid `/tmp` path collisions. |
| `thiserror` | `2` | Derive macro for typed error enums in library crates. `#[error("…")]` generates `Display`; `#[from]` generates `From` impls. Avoids the runtime cost and type erasure of `anyhow` in library code. |
| `anyhow` | `1` | Type-erased error propagation for binary `main()` functions. `anyhow::Result<T>` is `Result<T, anyhow::Error>`; the `?` operator converts any `std::error::Error` into it. Provides `Context::context()` for adding callsite annotations. |
| `rstest` | `0.23` | Parameterised test fixture macro. `#[rstest]` with `#[case(…)]` generates one test function per case without copy-pasting. Used for testing parsing, syscall arg validation, and format functions. |
| `proptest` | `1` | Property-based testing: generates random inputs, shrinks failing cases automatically. Used for parsing code and syscall argument validation where exhaustive enumeration is impractical. |
| `signal-hook` | `0.3` | Async-signal-safe flag registration: `signal_hook::flag::register(SIGTERM, Arc<AtomicBool>)`. Avoids unsafe signal handlers in higher-level programs by atomically setting a flag readable from the main loop. |
| `serial_test` | `3` | `#[serial]` test attribute to force sequential execution of tests that share process-global state (signal masks, environment variables, fd tables). Prevents races in nextest's parallel runner. |

#### `nix` feature flags

```toml
nix = { version = "0.29", features = [
    "fs",        # open, read, write, lseek, fstat, truncate, dup2
    "process",   # fork, exec, wait, getpid, getpgrp, setsid
    "signal",    # sigaction, sigprocmask, raise, SigSet::suspend
    "socket",    # socket, bind, connect, accept, send, recv
    "net",       # getaddrinfo is NOT here — nix 0.29 omits it; use libc
    "user",      # getpwnam, getgrnam, getpwuid, getgrgid
    "time",      # clock_gettime, clock_nanosleep, TimeSpec
    "mqueue",    # mq_open, mq_send, mq_receive, mq_getattr (NOT mq_notify — use libc)
    "inotify",   # inotify_init1, inotify_add_watch, inotify_rm_watch
    "fanotify",  # fanotify_init, fanotify_mark (some flags require libc — see rust-guidance.md)
    "event",     # eventfd
    "resource",  # getrlimit, setrlimit, getrusage
    "ioctl",     # ioctl_none, ioctl_read, ioctl_write_ptr
    "mount",     # mount, umount2
    "uio",       # readv, writev, preadv, pwritev
    "hostname",  # gethostname, sethostname
    "sched",     # sched_setaffinity, sched_getaffinity (NOT sched_setscheduler — use libc)
    "poll",      # poll, ppoll
    "term",      # tcgetattr, tcsetattr, cfmakeraw
    "ptrace",    # ptrace (PTRACE_ATTACH, PTRACE_CONT, etc.)
] }
```

Features not enabled (disabled by default in nix 0.29): `aio`, `zerocopy`, `dir`.

### `[workspace.lints]` — unified lint configuration

```toml
[workspace.lints.rust]
# unsafe_op_in_unsafe_fn is a hard error by default in edition 2024

[workspace.lints.clippy]
pedantic = "warn"
nursery  = "warn"
```

`pedantic` enables ~80 additional Clippy lints beyond the default, catching common
style issues: `cast_possible_truncation`, `cast_sign_loss`, `must_use_candidate`,
`redundant_closure_for_method_calls`, and others.

`nursery` enables experimental lints that are correct but may have false positives. These
are particularly useful for catching unnecessary clones, suboptimal iterator usage, and
missed opportunities for `const`.

Both are set to `"warn"` at the workspace level; the quality gate escalates to `-D warnings`
(all warnings become errors) at the command line, so they are effectively required.

---

## Member `Cargo.toml` patterns

### Minimal binary crate (e.g. `fileio/Cargo.toml`)

```toml
[package]
name = "fileio"
version = "0.1.0"
edition.workspace = true          # inherits "2024" from [workspace.package]

[dependencies]
anyhow   = { workspace = true }   # inherits version + features from [workspace.dependencies]
rustix   = { workspace = true }
nix      = { workspace = true }
libc     = { workspace = true }

[dev-dependencies]
rstest   = { workspace = true }
tempfile = { workspace = true }

[lints]
workspace = true                  # inherits pedantic + nursery lints
```

**`edition.workspace = true`** — dot-field syntax for workspace inheritance. Equivalent to
`edition = "2024"` but ensures consistency across all members without repetition.

**`{ workspace = true }`** — pulls version, features, and any patches from the workspace
`[workspace.dependencies]` table. Members cannot set their own version or add features on
top (without `[patch]`), which prevents version skew.

**`[dev-dependencies]`** — only compiled when running `cargo test` or `cargo nextest`.
`rstest` and `tempfile` are always dev-only; they never appear in production binaries.
Exception: when an integration test binary needs to create temp files at runtime (as
opposed to inside a `#[test]` fn), `tempfile` may need to be in `[dependencies]`.

**`[lints] workspace = true`** — inherits the `[workspace.lints]` block verbatim. Every
member must include this to pick up the pedantic/nursery configuration.

### Explicit `[[bin]]` entries (e.g. `seccomp/Cargo.toml`)

```toml
[[bin]]
name = "seccomp_deny_open"
path = "src/bin/seccomp_deny_open.rs"
```

Cargo's default convention discovers `src/bin/*.rs` automatically, but explicit entries
are required when:
- The binary name must differ from the file stem (e.g. `thread_incr_psem_unnamed` for
  `src/bin/thread_incr_psem.rs` to avoid file collision).
- `env!("CARGO_BIN_EXE_<name>")` in integration tests requires the name to be declared —
  Cargo only generates that variable for explicitly or auto-discovered `[[bin]]` entries.

Each `[[bin]]` entry creates one compiled binary under `target/debug/<name>` (or
`target/release/<name>`).

### Library crate — `tlpi_common/Cargo.toml`

```toml
[package]
name = "tlpi_common"
...

[dependencies]
libc      = { workspace = true }
nix       = { workspace = true }
rustix    = { workspace = true }
thiserror = { workspace = true }   # typed errors — never anyhow in a lib crate

[dev-dependencies]
rstest   = { workspace = true }
proptest = { workspace = true }
```

`tlpi_common` is the only `lib` crate (other than `libmod1`/`libmod2`). It provides shared
utilities — error types, daemon helpers, ename tables — used across multiple chapter crates.
Library crates use `thiserror` (typed errors) not `anyhow` (type-erased), so callers can
pattern-match on specific error variants.

### C dynamic library — `shlibs/libmod1/Cargo.toml`

```toml
[lib]
name       = "mod1"
crate-type = ["cdylib"]
```

**`crate-type = ["cdylib"]`** compiles the crate as a C-compatible shared library
(`libmod1.so` on Linux). This is the correct type for `dlopen`-able libraries:
- `cdylib` — no Rust-specific metadata; symbols are exported with C ABI. `dlsym` can
  find them by name.
- `rlib` — Rust-only static archive; cannot be `dlopen`'d.
- `dylib` — Rust dynamic library with Rust ABI; incompatible between compiler versions.

The `prog` binary `dlopen`s `libmod1.so` and `libmod2.so` at runtime to demonstrate
`dlopen`/`dlsym`/`dlclose` (TLPI §42). Both libraries are listed as workspace members
so they are built as part of `cargo build --workspace`.

---

## `.cargo/config.toml` — Cargo aliases

```toml
[alias]
check-all = "!just"
cov-check = "!just cov"
```

**`[alias]`** defines short `cargo <name>` commands. Two forms exist:
- Without `!`: a Cargo subcommand (`cargo build --release`, etc.)
- With `!`: an external shell command. `!just` runs the `just` binary from `$PATH`.

`cargo check-all` runs the full quality gate (all five steps) by delegating to `just`.
`cargo cov-check` runs only the coverage gate. Both are convenience shims so muscle
memory for `cargo` works; the real logic lives in the `justfile`.

---

## `justfile` — quality gate recipes

`just` is a command runner (similar to `make` but without implicit rules or tab sensitivity).
Recipes are called targets; `just` (no args) runs the `default` target.

### Coverage exclusion variable

```just
COV_EXCLUDES := `grep -v '^\s*#' coverage-excludes.txt | grep -v '^\s*$' | tr '\n' '|' | sed 's/|$//'`
```

This shell snippet runs at `just` startup and builds the value of `COV_EXCLUDES`:
1. `grep -v '^\s*#'` — strips comment lines (lines starting with optional whitespace then `#`).
2. `grep -v '^\s*$'` — strips blank lines.
3. `tr '\n' '|'` — joins remaining patterns with `|` (regex alternation separator).
4. `sed 's/|$//'` — removes the trailing `|` left by `tr`.

Result: a single regex like `daemon\.rs|error\.rs|ename\.rs|...` passed to
`--ignore-filename-regex`. This approach keeps the exclusion list human-readable in
`coverage-excludes.txt` while generating the exact flag format `cargo-llvm-cov` expects.

### Default recipe and individual steps

```just
default: fmt clippy build test cov
```

Running `just` (no args) executes all five steps in order. Each step is a separate recipe
so individual steps can be run in isolation (e.g. `just clippy` to re-lint after a small
edit).

```just
fmt:
    cargo fmt --check
```
Checks formatting without writing. Fails if any file differs from `rustfmt` output.
`rustfmt.toml` sets `max_width = 100`. Exit code 1 on any diff.

```just
clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings
```
`--all-targets` includes `[[bin]]`, `[lib]`, `[test]`, `[bench]`, and `[example]` targets.
`--all-features` enables every optional feature so conditional code is always checked.
`-- -D warnings` passes a flag to `rustc`: all warnings (including Clippy lints configured
as `warn`) become errors.

```just
build:
    cargo check --workspace
```
`cargo check` type-checks without producing binaries, which is faster than `cargo build`.
Catches missing imports, type errors, and lifetime violations.

```just
test:
    cargo nextest run --workspace
```
`cargo-nextest` is a parallel test runner that replaces `cargo test`. Key differences:
- Each test runs in its own process (no shared global state between tests).
- Tests run in parallel across all workspace members simultaneously.
- Better output: progress bar, per-test timing, structured failure reporting.
- Native JUnit XML output (used by the CI profile).
- `--workspace` runs all tests in all members.

```just
cov:
    cargo llvm-cov nextest --workspace --fail-under-lines 70 \
        --ignore-filename-regex '{{COV_EXCLUDES}}'
```
`cargo-llvm-cov` instruments the binary with LLVM source-based coverage (more accurate
than `gcov`-style coverage). `nextest` sub-command uses nextest as the test runner.
`--fail-under-lines 70` exits non-zero if global line coverage falls below 70%.
The threshold is 70% (not 80%) because TLPI examples are inherently interactive,
multi-process, or blocking — the non-testable portions are tracked in `coverage-excludes.txt`.
`{{COV_EXCLUDES}}` is just's variable interpolation syntax.

### Container targets

```just
container-build:
    DOCKER_BUILDKIT=1 docker build --target tester -t rust-tlpi-test:latest .
```
`DOCKER_BUILDKIT=1` enables BuildKit (parallel stage execution, `--mount=type=cache`).
`--target tester` stops at the `tester` stage and doesn't build any later stages.

```just
container-test: container-build
    docker run --rm \
        --security-opt seccomp=unconfined \
        -v "$(pwd)":/workspace:z \
        -v rust-tlpi-target:/workspace/target \
        rust-tlpi-test:latest \
        cargo nextest run --workspace --profile ci
```
Non-destructive CI test run. Flags:
- `--rm` — remove the container when it exits (no leftover state).
- `--security-opt seccomp=unconfined` — disable Docker's default seccomp profile so
  `seccomp_deny_open` and similar tests (which load their own filters) don't hit the
  host's whitelist.
- `-v "$(pwd)":/workspace:z` — bind-mount the source tree into the container. `:z`
  sets the SELinux label to allow container access (required on RHEL/Fedora hosts;
  harmless on Ubuntu).
- `-v rust-tlpi-target:/workspace/target` — named Docker volume for the `target/`
  directory, so compiled artifacts survive between `docker run` calls (avoids
  recompiling from scratch on each test run).
- `--profile ci` — uses the `ci` nextest profile from `.config/nextest.toml`.

```just
container-test-privileged: container-build
    docker run --rm \
        --privileged \
        --cgroupns=private \
        --pid=host \
        --security-opt seccomp=unconfined \
        -e TLPI_ALLOW_DESTRUCTIVE=1 \
        -v "$(pwd)":/workspace:z \
        -v rust-tlpi-target:/workspace/target \
        -v rust-tlpi-results:/workspace/test-results \
        -p 9000:9000 \
        rust-tlpi-test:latest \
        cargo nextest run --workspace --run-ignored=all --profile container
```
Full `[A]`-tagged destructive test run. Additional flags beyond `container-test`:
- `--privileged` — grants the container all Linux capabilities (`CAP_SYS_ADMIN`,
  `CAP_SYS_NICE`, `CAP_NET_ADMIN`, etc.). Required for mount, namespace, cgroup, and
  scheduler tests.
- `--cgroupns=private` — gives the container its own cgroup namespace. Without this,
  `cgroup_kill` and `cgroup_freeze` tests would operate on the host cgroup hierarchy.
- `--pid=host` — shares the host PID namespace, so `pidfd_open`, `process_madvise`, and
  `pidfd_send_signal` can find processes by their host PID.
- `-e TLPI_ALLOW_DESTRUCTIVE=1` — sets the environment variable that `#[ignore]`-tagged
  destructive tests check at runtime before proceeding.
- `-v rust-tlpi-results:/workspace/test-results` — named volume for JUnit XML and
  coverage reports produced by the container.
- `-p 9000:9000` — exposes port 9000 for the `is_seqnum_sv` / `is_echo_sv` socket
  server tests that bind to a fixed port.
- `--run-ignored=all` — runs both normal and `#[ignore]`-annotated tests.
- `--profile container` — uses the `container` nextest profile (4 threads, JUnit output).

---

## `.config/nextest.toml` — nextest profiles

```toml
[profile.default]
# Standard parallel test execution.
# nextest isolates each test in its own process.

[profile.container]
test-threads = 4
[profile.container.junit]
path = "test-results/junit.xml"

[profile.ci]
fail-fast = false
retries = 0
```

**`[profile.default]`** — baseline for all `cargo nextest run` invocations. No overrides
means nextest uses its built-in defaults: all logical CPUs, no retries, no JUnit output.

**`[profile.container]`** — used by `just container-test-privileged`. `test-threads = 4`
caps parallelism because privileged tests (mount, namespace, cgroup) can conflict with
each other when more than ~4 run simultaneously. JUnit XML is written to
`test-results/junit.xml` inside the container's volume for CI integration.

**`[profile.ci]`** — used by `just container-test`. `fail-fast = false` means all tests
run even if some fail, giving a complete failure report. `retries = 0` prevents flaky-test
masking in CI.

---

## `coverage-excludes.txt` — exclusion list

A text file with one ERE (extended regular expression) pattern per line. Blank lines and
`#`-prefixed comment lines are stripped by the `justfile` pipeline. The patterns are joined
into a single alternation (`pat1|pat2|...`) passed as `--ignore-filename-regex`.

`cargo-llvm-cov` compares each source file path against this regex and omits matching
files from the coverage report. This is file-level exclusion (not line-level `#[allow]`),
so entire binaries that cannot be meaningfully tested are dropped from the denominator.

Categories maintained in the file:

| Category | Why excluded |
|---|---|
| **inlining** | LLVM inlines rustix/nix internals into some files, attributing unvisited arms of internal match tables to those source lines, inflating the uncovered count. |
| **fork/exec** | The child process after `fork()` / `execve()` runs outside the llvm-cov instrumented image; its branches are never recorded. |
| **interactive / job-control** | Require a real terminal, SIGIO on a tty fd, or a session-leader process; cannot be driven by nextest subprocess. |
| **server loops** | Block indefinitely waiting for clients; nextest spawns and kills them, so only the client side is instrumented. |
| **[C]-tagged** | Require an external target PID or signal as a CLI argument; cannot construct a valid invocation inside a unit test. |
| **privileged** | Require `CAP_SYS_ADMIN`, `CAP_SYS_NICE`, `O_DIRECT`, `chown` privilege, or a specific kernel version; not present in standard CI. |
| **seccomp / landlock** | Filters and rules are process-global and irreversible; loading them inside the llvm-cov subprocess corrupts the test process. |
| **SysV IPC utilities** | Majority of code is in `run()` which calls `msgget`/`semget`/`shmget` directly; tests cover only the usage-print branch (~25–32%). |
| **pmsg notify** | Block in `sigwaitinfo`/`sigsuspend`/`pthread_cond_wait` waiting for a message; cannot run to completion inside llvm-cov subprocess. |
| **misc untestable** | Various blocking-stdin, procfs-dependent, or integration-only binaries. |

---

## `Dockerfile` — multi-stage test image

The Dockerfile uses Docker's multi-stage build to separate concerns into three stages.
BuildKit is required (`DOCKER_BUILDKIT=1`) for `--mount=type=cache` and parallel stage
execution.

### Stage 1: `base` — system packages and Rust toolchain

```dockerfile
FROM ubuntu:24.04 AS base

ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_TARGET_DIR=/workspace/target \
    PATH="/usr/local/cargo/bin:$PATH"
```

`DEBIAN_FRONTEND=noninteractive` suppresses interactive prompts from `apt-get` (timezone
selection, etc.). `CARGO_HOME` and `RUSTUP_HOME` are set to system-wide paths so Rust is
available to all users in the image. `CARGO_TARGET_DIR=/workspace/target` redirects
compiled artifacts to a specific path that can be bind-mounted as a Docker volume,
persisting the build cache between container invocations.

```dockerfile
RUN apt-get update && apt-get install -y --no-install-recommends \
    curl ca-certificates \
    build-essential pkg-config \
    libseccomp-dev \
    libacl1-dev \
    libpam0g-dev \
    llvm-18 \
    netbase \
    iproute2 procps strace \
    linux-headers-generic && \
    rm -rf /var/lib/apt/lists/*
```

Native library packages required at link time:
- **`build-essential`** — `gcc`, `g++`, `make`; required for crates with `build.rs` that
  compile C code (`libseccomp-sys`, `posix-acl`, `cgroups-rs`).
- **`pkg-config`** — used by `build.rs` scripts to locate native library headers and link
  flags (e.g. `libseccomp`, `libacl1`).
- **`libseccomp-dev`** — development headers and `.so` for `libseccomp-sys` (Rust bindings
  to libseccomp). The `-dev` package includes `libseccomp.h` and `libseccomp.so`.
- **`libacl1-dev`** — headers for `posix-acl` crate's C bindings (`acl_get_file`, etc.).
- **`libpam0g-dev`** — PAM development headers; used by `check_password.rs` if built.
- **`llvm-18`** — provides `llvm-profdata-18` and `llvm-cov-18` used by `cargo-llvm-cov`
  to merge raw coverage profiles and produce HTML/lcov reports.
- **`netbase`** — installs `/etc/services` and `/etc/protocols` needed by
  `getservbyname`/`getprotobyname` in socket tests.
- **`linux-headers-generic`** — raw kernel `ioctl` constants used in some examples.
- **`iproute2 procps strace`** — diagnostic tools for debugging inside the container
  (`ip`, `ps`, `strace`); not required for the build.

```dockerfile
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
    sh -s -- -y --default-toolchain stable --profile minimal --no-modify-path && \
    /usr/local/cargo/bin/rustup toolchain install nightly --profile minimal
```

Installs Rust via `rustup`. `--profile minimal` installs only `rustc` and `cargo` (no
docs, no clippy yet). Nightly is installed as a secondary toolchain because some
`cargo-llvm-cov` profiling flags require it for source-based instrumentation.

```dockerfile
RUN /usr/local/cargo/bin/cargo install cargo-nextest cargo-llvm-cov just --locked
```

Installs the three CLI tools used by the quality gate. `--locked` pins to the exact
versions in each tool's `Cargo.lock` for reproducibility.

### Stage 2: `deps` — manifest-only dependency pre-fetch

```dockerfile
FROM base AS deps
WORKDIR /workspace

COPY Cargo.toml Cargo.lock ./
COPY tlpi_common/Cargo.toml  tlpi_common/Cargo.toml
COPY fileio/Cargo.toml       fileio/Cargo.toml
# ... one COPY per workspace member ...
```

Only `Cargo.toml` and `Cargo.lock` files are copied — no source code. This creates a
Docker layer that changes only when dependency versions change (i.e. when `Cargo.lock`
is updated), not on every source edit. Docker's layer cache reuses this step on
subsequent builds, avoiding a full `cargo fetch` each time.

```dockerfile
RUN mkdir -p tlpi_common/src && echo "pub fn _stub() {}" > tlpi_common/src/lib.rs && \
    for m in getopt fileio ...; do \
        mkdir -p ${m}/src/bin && \
        echo 'fn main() {}' > ${m}/src/bin/stub.rs; \
    done
```

`cargo fetch` requires valid source files to resolve workspace members (it tries to parse
`Cargo.toml` for each member to find its type — lib or bin). Placeholder sources satisfy
Cargo's requirements without revealing any real code. `tlpi_common` gets a `lib.rs` (it's
a library crate); all binary-crate members get a `src/bin/stub.rs`.

```dockerfile
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    /usr/local/cargo/bin/cargo fetch
```

`--mount=type=cache` is a BuildKit-only feature that mounts a persistent cache directory
that survives across image rebuilds. The cargo registry cache (`~/.cargo/registry`) holds
downloaded `.crate` tarballs; the git cache holds cloned dependency repositories. These
mounts mean crates are downloaded once and reused on subsequent builds even if the image
layer is invalidated.

### Stage 3: `tester` — full source and test runner

```dockerfile
FROM base AS tester
WORKDIR /workspace
COPY . /workspace/
```

Note: this stage starts from `base`, **not** from `deps`. The `deps` stage's purpose was
only to pre-warm caches; the `tester` stage copies the full source tree fresh. Docker
shares the BuildKit cache mounts between stages, so the fetched registry packages are
still available during the `cargo check` below.

```dockerfile
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/workspace/target \
    /usr/local/cargo/bin/cargo check --workspace
```

A compile check is run at image build time. This means a broken import or type error
causes `docker build` to fail, so the image is never tagged unless the workspace compiles.
The `/workspace/target` cache mount persists compiled artifacts between image builds,
making incremental rebuilds fast.

```dockerfile
CMD ["/usr/local/cargo/bin/cargo", "nextest", "run", "--workspace", \
     "--message-format=libtest-json"]
```

The default command when `docker run` is invoked without arguments. Runs all
non-`#[ignore]` tests in JSON format (compatible with CI test result parsers). The
`just container-test` and `just container-test-privileged` recipes override this CMD
with their own arguments, so the default only applies to bare `docker run` usage.

---

## `Cargo.lock` — committed lock file

`Cargo.lock` is committed to the repository. This follows the Cargo convention for
*application workspaces* (as opposed to *library crates*):

- **Library crates** should not commit `Cargo.lock` — consumers resolve their own
  dependency graph and a committed lock would be ignored by `cargo` anyway.
- **Application workspaces** (binaries, test suites) should commit `Cargo.lock` to
  guarantee that every contributor and every CI run builds with the exact same dependency
  versions. This prevents "works on my machine" failures caused by a transitive dependency
  releasing a patch version with a regression.

Because `resolver = "2"` is set and all dependencies use `{ workspace = true }`,
updating a dependency requires a single change in `[workspace.dependencies]` followed
by `cargo update -p <crate>`, which updates `Cargo.lock` in a reviewable diff.

---

## `rustfmt.toml` — formatter configuration

```toml
max_width = 100
imports_granularity = "Module"
group_imports = "StdExternalCrate"
```

**`max_width = 100`** — raises the line-length limit from rustfmt's default of 100
(already 100, but explicitly set to make the policy visible and prevent accidental
changes from a local `rustfmt.toml` higher up the directory tree).

**`imports_granularity = "Module"`** — controls how `use` statements are merged or split.
`"Module"` groups all items from the same module path into one `use` statement:
```rust
// Granularity: Module
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction};

// Granularity: Item (default)
use nix::sys::signal::SaFlags;
use nix::sys::signal::SigAction;
// ...
```
The `"Module"` setting produces denser import blocks that are easier to scan.

**`group_imports = "StdExternalCrate"`** — splits `use` statements into three blank-line-
separated groups in this order:
1. `std` / `core` / `alloc` (standard library)
2. External crates (`nix`, `rustix`, `anyhow`, etc.)
3. Crate-local imports (`super::`, `crate::`)

This matches the import ordering rule in `CLAUDE.md` and is enforced automatically by
`cargo fmt`. The `cargo fmt --check` step in the quality gate fails if imports are in the
wrong group or order.

---

## `deny.toml` — `cargo-deny` configuration

`cargo deny check` validates the entire dependency graph against four independent checks.
All four run together; any failure exits non-zero.

### `[graph]` — target platforms

```toml
[graph]
targets = [
    { triple = "x86_64-unknown-linux-gnu" },
    { triple = "aarch64-unknown-linux-gnu" },
]
```

Limits license and ban checks to dependencies that are actually compiled for these
targets. Platform-specific dependencies pulled in only on Windows or macOS are excluded
from the analysis. Both x86_64 (development and CI) and aarch64 (Apple Silicon / ARM
servers) are checked.

### `[licenses]` — SPDX allowlist

```toml
[licenses]
version = 2
allow = [
    "MIT",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Unicode-DFS-2016",
    "Unicode-3.0",
    "Zlib",
]
```

Any dependency that carries a license not in this list causes `cargo deny check` to
fail. This prevents accidentally pulling in GPL, LGPL, or proprietary-licensed
dependencies. `Apache-2.0 WITH LLVM-exception` is required for LLVM-derived crates
(including some `rustix` internals). `Unicode-DFS-2016` and `Unicode-3.0` cover ICU
data crates used by some dependencies for character classification.

### `[bans]` — dependency policy

```toml
[bans]
multiple-versions = "warn"
wildcards = "deny"
```

**`multiple-versions = "warn"`** — warns when two different versions of the same crate
appear in the dependency graph (e.g. `syn 1.x` and `syn 2.x`). Duplicate versions
increase compile time and binary size. Warnings rather than errors allow transitive
duplicates that are hard to avoid without forking upstream crates.

**`wildcards = "deny"`** — forbids `version = "*"` in `Cargo.toml` dependency
specifications. Wildcard versions opt out of SemVer pinning entirely; any breaking
release of the dependency would silently compile. All dependencies in this workspace use
explicit version constraints (`"0.29"`, `"1"`, etc.).

### `[advisories]` — CVE scanning

```toml
[advisories]
version = 2
db-path = "~/.cargo/advisory-db"
db-urls = ["https://github.com/rustsec/advisory-db"]
ignore = []
```

Checks every dependency version against the RustSec advisory database — the Rust
community's CVE/vulnerability tracking registry. `db-path` is a local clone of the
advisory database; `cargo deny` fetches/updates it on first run. `ignore = []` means no
known vulnerabilities are suppressed; any advisory match is a hard failure. To suppress
a false positive (e.g. an advisory that does not apply to this usage), add its ID to
`ignore` with a comment explaining why.

### `[sources]` — registry allowlist

```toml
[sources]
unknown-registry = "deny"
unknown-git = "deny"
allow-registry = ["https://github.com/rust-lang/crates.io-index"]
```

Ensures all dependencies come from crates.io and nowhere else. `unknown-registry` and
`unknown-git` deny any dependency that points to an unrecognised registry or arbitrary
git URL. This prevents supply-chain attacks where a compromised fork is substituted for
an official crate.

---

## `.devcontainer/` — VS Code Dev Container

The `.devcontainer/` directory configures a VS Code Dev Container — a reproducible
development environment that runs inside Docker. Opening the project in VS Code (or
GitHub Codespaces) with the Dev Containers extension automatically builds and starts this
container instead of using the host machine's toolchain.

### `devcontainer.json`

```json
{
  "name": "rust-tlpi-dev",
  "build": {
    "dockerfile": "../Dockerfile",
    "target": "tester"
  }
}
```

Reuses the existing `Dockerfile` (one stage up from `.devcontainer/`) and builds the
`tester` stage — the same image used by `just container-test`. This avoids maintaining a
separate development Dockerfile.

**`features`:**
```json
"features": {
  "ghcr.io/anthropics/devcontainer-features/claude-code:1": {}
}
```
Installs Claude Code (the CLI) inside the container, enabling AI-assisted development
without any additional setup.

**`mounts`:**
```json
"mounts": [
  "source=${localEnv:HOME}/.claude,target=/root/.claude,type=bind,consistency=cached",
  "source=rust-tlpi-cargo-registry,target=/usr/local/cargo/registry,type=volume",
  "source=rust-tlpi-cargo-git,target=/usr/local/cargo/git,type=volume",
  "source=rust-tlpi-target,target=/workspace/target,type=volume"
]
```

- **`.claude` bind mount** — shares Claude Code credentials from the host so the CLI
  doesn't need to re-authenticate after each container rebuild.
- **Named volumes for Cargo caches** — `rust-tlpi-cargo-registry` and
  `rust-tlpi-cargo-git` persist the downloaded crate registry across container rebuilds,
  avoiding a full re-download every time the image is updated.
- **`rust-tlpi-target` volume** — persists compiled artifacts. On macOS and WSL2 this is
  critical for performance: bind-mounting a large `target/` directory onto those hosts is
  slow due to filesystem translation overhead; a named volume stays inside the Docker VM
  and is much faster.

**`postCreateCommand`:**
```json
"postCreateCommand": "cargo check --workspace"
```
Runs `cargo check` once after the container is first created, pre-warming the build cache
and verifying the environment is functional before the developer types their first command.

**VS Code extensions installed automatically:**
- `rust-lang.rust-analyzer` — Rust language server: completions, go-to-definition, inline
  errors, refactoring.
- `tamasfe.even-better-toml` — Syntax highlighting and schema validation for `Cargo.toml`,
  `deny.toml`, `rustfmt.toml`, `justfile`, etc.
- `serayuzgur.crates` — Shows outdated dependency versions directly in `Cargo.toml` with
  inline annotations.

### `init-firewall.sh` — egress restriction

```bash
ALLOWED_DOMAINS=(
    "api.anthropic.com"
    "statsig.anthropic.com"
    "sentry.io"
)
```

An `iptables`/`ip6tables` script run as root via `onCreateCommand`. It resolves the
Anthropic API domains to IP addresses and installs `OUTPUT` chain rules that:
1. Allow loopback traffic.
2. Allow `ESTABLISHED`/`RELATED` connections (responses to requests already in flight).
3. Allow DNS (port 53) so domain resolution continues to work.
4. Allow the resolved Anthropic IPs.
5. `DROP` all other outbound traffic.

This restricts Claude Code's network access to only what it needs for inference, preventing
any supply-chain or prompt-injection attack from exfiltrating data to arbitrary hosts.
The script is optional — the `initializeCommand` and `onCreateCommand` entries in
`devcontainer.json` guard with `[ -f .devcontainer/init-firewall.sh ] &&` so it is a
no-op if the file is removed.
