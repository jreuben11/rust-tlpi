# Safe Container Testing Plan for rust-tlpi

This document covers the full strategy for running `[A]`-tagged (destructive/privileged)
rust-tlpi tests inside isolated Docker containers, with volume mounts and structured output
for observability.

---

## 1. Claude Code Inside a Container

### Recommended: Run Claude Code in a dev container

Define `.devcontainer/devcontainer.json` using the official Claude Code dev container
feature. Claude Code executes commands inside the container while edits land on the local
repo; no manual `docker exec` required.

```json
{
  "name": "rust-tlpi-dev",
  "image": "ghcr.io/your-org/rust-tlpi:dev",
  "features": {
    "ghcr.io/anthropics/devcontainer-features/claude-code:1": {}
  },
  "mounts": [
    "source=${localEnv:HOME}/.claude,target=/root/.claude,type=bind"
  ],
  "containerEnv": {
    "DISABLE_AUTOUPDATER": "1",
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1"
  }
}
```

Mount `~/.claude` to persist credentials across container rebuilds.

### Safety guardrails

| Rule | Reason |
|---|---|
| **Never mount the Docker socket** (`/var/run/docker.sock`) | Grants full host access; defeats all isolation |
| **Never mount `~/.ssh` or cloud credentials** | Accessible to any prompt-injected command |
| Use `--dangerously-skip-permissions` / `bypassPermissions` **only inside containers** | Acceptable blast radius when the container is disposable |
| Restrict egress via `init-firewall.sh` | Prevents exfiltration via malicious repo content |
| Use repository-scoped tokens, not personal tokens | Limits credential blast radius |

### Network isolation pattern

The reference implementation at `github.com/anthropics/claude-code/.devcontainer/init-firewall.sh`
blocks all egress except Anthropic auth/inference domains. Copy and adapt this script to
the `rust-tlpi` devcontainer for any CI or automated-agent usage.

### Permission mode for automated runs

Set `"mode": "bypassPermissions"` in the agent config (or pass `--dangerously-skip-permissions`)
only when Claude Code is running inside a container with no sensitive mounts. Never use
this mode from a host with mounted secrets.

---

## 2. Rust Docker Testing: `testcontainers-rs`

### Crate selection

| Crate | Role | Use |
|---|---|---|
| `testcontainers = "0.27"` | Container lifecycle in tests | Primary — use this |
| `testcontainers-modules = "0.11"` | Pre-built typed images (Redis, Postgres …) | Optional for non-TLPI infra |
| `bollard = "0.21"` | Low-level Docker Engine API client | testcontainers uses it internally; use directly only for advanced orchestration |

Add to workspace `Cargo.toml`:

```toml
[dev-dependencies]
testcontainers = { version = "0.27", features = ["blocking"] }
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

### API overview

```rust
use testcontainers::{core::{ImageExt, Mount, WaitFor}, runners::AsyncRunner, GenericImage};

#[tokio::test]
async fn test_namespace_isolation() -> anyhow::Result<()> {
    let container = GenericImage::new("rust-tlpi-test", "latest")
        .with_privileged(true)                                   // [A] tests
        .with_cap_add("SYS_ADMIN")                              // namespaces, cgroups
        .with_exposed_port(9000_u16.tcp())                      // debug/results port
        .with_mount(Mount::bind_mount(
            std::env::current_dir()?.to_str().unwrap(),
            "/workspace",
        ))
        .with_env_var("TLPI_ALLOW_DESTRUCTIVE", "1")
        .with_wait_for(WaitFor::message_on_stdout("ready"))
        .start()
        .await?;

    let port = container.get_host_port_ipv4(9000).await?;
    // read structured results from http://127.0.0.1:{port}/results
    Ok(())
}
```

### Parallelization

Every container gets a randomly assigned host port. `cargo nextest run` (and plain
`cargo test`) run tests in parallel by default — no coordination needed because
there are no shared ports or IPC objects between test containers.

`nextest` runs each test in its own process, which gives stronger isolation: a panic
in one test cannot corrupt another test's container handle.

### Cleanup guarantees

| Scenario | Outcome |
|---|---|
| Normal test end | `Drop` on `Container`/`ContainerAsync` removes container immediately |
| Test panics | Rust unwind calls `Drop` → container removed |
| Process killed (`kill -9`) | **Ryuk reaper** sidecar detects socket drop → removes all labeled containers within ~10 s |
| `TESTCONTAINERS_RYUK_DISABLED=1` | Only `Drop`-based cleanup; `kill -9` leaves orphans |

Ryuk is enabled by default; never disable it in CI. To keep a container alive after a
test for manual inspection, set `TESTCONTAINERS_COMMAND=keep`.

### Docker unavailability

testcontainers-rs does not auto-skip when Docker is absent — `.start()` returns an
error. Guard `[A]`-category container tests with the existing project convention:

```rust
#[tokio::test]
#[ignore = "requires Docker with privileged mode; set TLPI_ALLOW_DESTRUCTIVE=1"]
async fn test_clone_namespace() -> anyhow::Result<()> {
    if std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_err() {
        return Ok(());
    }
    // ...
}
```

---

## 3. Docker Image

### Base image: `ubuntu:24.04`

| Property | Value | Why it matters |
|---|---|---|
| Kernel headers | 6.8 | landlock ABI v4, fanotify FAN_REPORT_FID, pidfd, cgroup v2 full controllers |
| glibc | 2.39 | all modern syscall wrappers |
| libseccomp | 2.5.5 | required by `libseccomp` crate 0.3 (`ScmpAction::Notify` API, level 6) |
| llvm-18 | bundled | `cargo-llvm-cov` needs `llvm-profdata` / `llvm-cov` |

Debian bookworm (kernel 6.1) misses landlock ABI v4 and some newer pidfd features.
Fedora 40 works but complicates the apt-based package list. Arch is non-reproducible.

### Required packages

```dockerfile
RUN apt-get update && apt-get install -y --no-install-recommends \
    # Rust toolchain bootstrap
    curl ca-certificates \
    # C build toolchain (crates with build.rs FFI links)
    build-essential pkg-config \
    # Native libs linked by Rust crates
    libseccomp-dev \        # libseccomp crate 0.3 — links libseccomp.so
    libacl1-dev \           # posix-acl crate (acl-sys) — links libacl.so
    libpam0g-dev \          # loginacct/ chapter — links libpam.so
    # Coverage tooling
    llvm-18 \               # cargo-llvm-cov: llvm-profdata + llvm-cov
    # Debugging / manual inspection inside container
    iproute2 procps strace \
    # Linux kernel headers (raw ioctl constants)
    linux-headers-generic && \
    rm -rf /var/lib/apt/lists/*
```

**Not needed** (pure-Rust crates): `libcap-dev` (`caps` 0.5 reads `/proc`), `liburing-dev`
(`io-uring` 0.7 is pure-Rust), `liblandlock-dev` (`landlock` 0.4 calls syscalls via `libc`),
`libcgroups-dev` (`cgroups-rs` 0.5 uses `std::fs`).

### `docker run` flags by test category

| Category | Flags |
|---|---|
| `[A]` namespaces, cgroups, mount | `--privileged --cgroupns=private` |
| `[A]` capabilities | `--cap-add=ALL` (or `--privileged`) |
| `[A]` seccomp + io_uring + fanotify | `--security-opt seccomp=unconfined` |
| pidfd, cross-PID signal tests | `--pid=host` |
| SysV/POSIX IPC, normal unit tests | no extra flags |

Full `[A]`-suite invocation:

```bash
docker run --rm --privileged --pid=host \
    --cgroupns=private \
    --security-opt seccomp=unconfined \
    -e TLPI_ALLOW_DESTRUCTIVE=1 \
    -v "$(pwd)":/workspace:z \
    -v rust-tlpi-cargo-registry:/usr/local/cargo/registry \
    -v rust-tlpi-cargo-git:/usr/local/cargo/git \
    -v rust-tlpi-target:/workspace/target \
    -p 9000:9000 \
    rust-tlpi-test:latest \
    cargo nextest run --workspace --include-ignored
```

### Host kernel requirements

The container shares the host kernel. The host must have:

```
CONFIG_USER_NS=y + kernel.unprivileged_userns_clone=1  # namespaces
CONFIG_CGROUPS=y + cgroup v2 at /sys/fs/cgroup          # cgroups
CONFIG_IO_URING=y + kernel.io_uring_disabled=0          # io_uring
CONFIG_SECURITY_LANDLOCK=y in LSM list                  # landlock
CONFIG_SECCOMP=y + CONFIG_SECCOMP_FILTER=y              # seccomp
```

Ubuntu 24.04 as the host (kernel 6.8) satisfies all of these out of the box.

---

## 4. Volume Mounts and Observability

### Mounts

```bash
-v "$(pwd)":/workspace:z                           # source code (ro for read-only safety)
-v rust-tlpi-cargo-registry:/usr/local/cargo/registry  # crate download cache
-v rust-tlpi-cargo-git:/usr/local/cargo/git            # git deps cache
-v rust-tlpi-target:/workspace/target                  # build artifacts (named vol = fast)
-v rust-tlpi-results:/workspace/test-results           # structured output
```

Set in image: `ENV CARGO_HOME=/usr/local/cargo CARGO_TARGET_DIR=/workspace/target`.

Use `BuildKit` `--mount=type=cache` in the Dockerfile to avoid re-downloading crates on
every `docker build`:

```dockerfile
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/workspace/target \
    cargo nextest run --workspace
```

### Observability — not a black box

Run the test binary with structured output formats and export them:

```bash
# Machine-readable per-test results with timing
cargo nextest run --workspace --message-format=libtest-json \
    2>&1 | tee /workspace/test-results/results.json

# JUnit XML for CI systems (GitHub Actions, GitLab CI, Jenkins)
cargo nextest run --workspace \
    --junit-path /workspace/test-results/junit.xml

# Coverage in LCOV format (Codecov, SonarQube, genhtml)
cargo llvm-cov nextest --workspace \
    --ignore-filename-regex "$(cat coverage-excludes.txt | ...)" \
    --lcov --output-path /workspace/test-results/lcov.info \
    --html --output-dir /workspace/test-results/html-cov
```

Mount `/workspace/test-results` as a named volume; after the run use
`docker cp <container>:/workspace/test-results ./test-results` or read from the
named volume on the host.

### In-container debug port (port 9000)

For tests that need to observe running daemon/server behaviour (not just pass/fail),
expose a lightweight HTTP status endpoint inside the container:

```rust
// In integration test harness: spawn tiny warp/axum server on :9000
// that serves GET /status and GET /results as JSON
```

Map `-p 9000:9000` so the host can `curl http://localhost:9000/status` while the
test runs — this makes daemon lifecycle and IPC tests observable without relying solely
on process exit codes.

---

## 5. Dockerfile

```dockerfile
# ── Stage 1: system deps + Rust toolchain ─────────────────────────────────────
FROM ubuntu:24.04 AS base

ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_TARGET_DIR=/workspace/target \
    PATH="/usr/local/cargo/bin:$PATH"

RUN apt-get update && apt-get install -y --no-install-recommends \
    curl ca-certificates build-essential pkg-config \
    libseccomp-dev libacl1-dev libpam0g-dev \
    llvm-18 \
    iproute2 procps strace \
    linux-headers-generic && \
    rm -rf /var/lib/apt/lists/*

# Install Rust stable + nightly (llvm-cov needs nightly for some flags)
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
    sh -s -- -y --default-toolchain stable --profile minimal && \
    rustup toolchain install nightly --profile minimal && \
    cargo install cargo-nextest cargo-llvm-cov just --locked

# ── Stage 2: dependency pre-fetch (layer cache) ───────────────────────────────
FROM base AS deps
WORKDIR /workspace
COPY Cargo.toml Cargo.lock ./
# Copy stub lib.rs for every member so `cargo fetch` resolves the full dep graph
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    mkdir -p tlpi_common/src && echo "pub fn stub(){}" > tlpi_common/src/lib.rs && \
    cargo fetch

# ── Stage 3: full test runner ─────────────────────────────────────────────────
FROM deps AS tester
COPY . /workspace/
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/workspace/target \
    cargo check --workspace

# Default: run non-destructive tests (no --include-ignored)
CMD ["cargo", "nextest", "run", "--workspace", \
     "--message-format=libtest-json"]
```

Build and run:

```bash
# Build image
docker build --target tester -t rust-tlpi-test:latest .

# Non-destructive tests (CI default)
docker run --rm \
    -v "$(pwd)":/workspace:z \
    -v rust-tlpi-target:/workspace/target \
    rust-tlpi-test:latest

# Full [A]-tagged destructive tests (privileged CI or local container)
docker run --rm --privileged --cgroupns=private --pid=host \
    --security-opt seccomp=unconfined \
    -e TLPI_ALLOW_DESTRUCTIVE=1 \
    -v "$(pwd)":/workspace:z \
    -v rust-tlpi-target:/workspace/target \
    -v rust-tlpi-results:/workspace/test-results \
    -p 9000:9000 \
    rust-tlpi-test:latest \
    cargo nextest run --workspace --include-ignored \
        --junit-path /workspace/test-results/junit.xml
```

---

## 6. Additional Recommendations

### Use `--cgroupns=private` not `--cgroupns=host`

`--cgroupns=private` gives the container its own cgroup namespace so cgroup-related
tests do not see (or interfere with) the host's cgroup tree. `--privileged` alone does
not isolate cgroups.

### `just` target for container tests

Add a `just container-test` recipe that wraps the full `docker run` invocation so the
exact flags are never typed by hand:

```makefile
container-test:
    docker run --rm --privileged --cgroupns=private --pid=host \
        --security-opt seccomp=unconfined \
        -e TLPI_ALLOW_DESTRUCTIVE=1 \
        -v "$(shell pwd)":/workspace:z \
        -v rust-tlpi-target:/workspace/target \
        rust-tlpi-test:latest \
        cargo nextest run --workspace --include-ignored
```

### IPC namespace isolation for SysV tests

Run SysV IPC tests (`svmsg_rm`, `svsem_rm`, `svshm_rm`) in a container with a private
IPC namespace (default with `docker run`). The container's IPC objects are invisible
to the host and are destroyed when the container exits, preventing leaked semaphore sets
or shared memory segments even if tests crash.

### Separate privileged and non-privileged CI jobs

- **Job 1** (every PR): `docker run` with no extra flags, runs all unit tests. Fast (~2 min).
- **Job 2** (main branch only, or manual trigger): `docker run --privileged ...` with
  `TLPI_ALLOW_DESTRUCTIVE=1`, runs `--include-ignored`. Slow (~10 min).

This prevents privileged containers from running on untrusted PRs.

### cargo-nextest + testcontainers parallelism ceiling

`nextest` default thread count is `num_cpus`. Each test that starts a container adds
Docker overhead (~0.5–2 s per container). For container tests, cap parallelism to avoid
Docker daemon saturation:

```toml
# .config/nextest.toml
[profile.container]
test-threads = 4
```

Run container tests with: `cargo nextest run --profile container --workspace --include-ignored`.

### Credential hygiene for automated Claude Code runs

When running Claude Code as an automated agent inside the privileged container:
- Pass `ANTHROPIC_API_KEY` via `--env-file` (never baked into the image)
- Use a CI-scoped key with spend limits
- Apply the `init-firewall.sh` network restriction to block all egress except
  `api.anthropic.com` and `statsig.anthropic.com`
