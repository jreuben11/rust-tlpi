# rust-tlpi test image
# See safe-container-testing-plan.md for full rationale.
#
# Stage 1 (base): system packages + Rust toolchain
# Stage 2 (deps): workspace dependency pre-fetch with BuildKit cache
# Stage 3 (tester): full source + default CMD runs non-destructive tests
#
# Build:
#   docker build --target tester -t rust-tlpi-test:latest .
#
# Run non-destructive (CI default):
#   docker run --rm -v "$(pwd)":/workspace:z rust-tlpi-test:latest
#
# Run [A]-tagged destructive tests (requires privileged host):
#   docker run --rm --privileged --cgroupns=private --pid=host \
#     --security-opt seccomp=unconfined -e TLPI_ALLOW_DESTRUCTIVE=1 \
#     -v "$(pwd)":/workspace:z rust-tlpi-test:latest \
#     cargo nextest run --workspace --include-ignored

# ── Stage 1: system deps + Rust toolchain ──────────────────────────────────────
FROM ubuntu:24.04 AS base

ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_TARGET_DIR=/workspace/target \
    PATH="/usr/local/cargo/bin:$PATH"

RUN apt-get update && apt-get install -y --no-install-recommends \
    # Rust toolchain bootstrap
    curl ca-certificates \
    # C build toolchain (crates with build.rs FFI links)
    build-essential pkg-config \
    # Native libs linked by Rust crates:
    libseccomp-dev \
    libacl1-dev \
    libpam0g-dev \
    # Coverage tooling (cargo-llvm-cov uses llvm-profdata / llvm-cov)
    llvm-18 \
    # /etc/services (needed by getservbyname tests)
    netbase \
    # Debugging / manual inspection inside container
    iproute2 procps strace \
    # Linux kernel headers (raw ioctl constants)
    linux-headers-generic && \
    rm -rf /var/lib/apt/lists/*

# Install Rust stable + nightly (llvm-cov needs nightly for some instrumentation flags)
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
    sh -s -- -y --default-toolchain stable --profile minimal --no-modify-path && \
    /usr/local/cargo/bin/rustup toolchain install nightly --profile minimal

# Install Cargo tools used by justfile
RUN /usr/local/cargo/bin/cargo install cargo-nextest cargo-llvm-cov just --locked

# ── Stage 2: dependency pre-fetch (layer cache) ────────────────────────────────
FROM base AS deps
WORKDIR /workspace

# Copy only the manifest files so dependency layers are cached independently
# from source changes.  BuildKit cache mount keeps the registry across builds.
COPY Cargo.toml Cargo.lock ./

# Copy each member's Cargo.toml into the correct subdirectory path.
# Members that declare [[bin]] need a placeholder src to satisfy cargo.
COPY tlpi_common/Cargo.toml          tlpi_common/Cargo.toml
COPY getopt/Cargo.toml               getopt/Cargo.toml
COPY fileio/Cargo.toml               fileio/Cargo.toml
COPY filebuff/Cargo.toml             filebuff/Cargo.toml
COPY filelock/Cargo.toml             filelock/Cargo.toml
COPY files/Cargo.toml                files/Cargo.toml
COPY dirs_links/Cargo.toml           dirs_links/Cargo.toml
COPY xattr/Cargo.toml                xattr/Cargo.toml
COPY syslim/Cargo.toml               syslim/Cargo.toml
COPY mmap/Cargo.toml                 mmap/Cargo.toml
COPY memalloc/Cargo.toml             memalloc/Cargo.toml
COPY vmem/Cargo.toml                 vmem/Cargo.toml
COPY proc/Cargo.toml                 proc/Cargo.toml
COPY proccred/Cargo.toml             proccred/Cargo.toml
COPY users_groups/Cargo.toml         users_groups/Cargo.toml
COPY procexec/Cargo.toml             procexec/Cargo.toml
COPY sysinfo/Cargo.toml              sysinfo/Cargo.toml
COPY signals/Cargo.toml              signals/Cargo.toml
COPY time/Cargo.toml                 time/Cargo.toml
COPY timers/Cargo.toml               timers/Cargo.toml
COPY pgsjc/Cargo.toml                pgsjc/Cargo.toml
COPY altio/Cargo.toml                altio/Cargo.toml
COPY acl/Cargo.toml                  acl/Cargo.toml
COPY io_uring/Cargo.toml             io_uring/Cargo.toml
COPY sockets/Cargo.toml              sockets/Cargo.toml
COPY pipes/Cargo.toml                pipes/Cargo.toml
COPY pidfd/Cargo.toml                pidfd/Cargo.toml
COPY procpri/Cargo.toml              procpri/Cargo.toml
COPY procres/Cargo.toml              procres/Cargo.toml
COPY progconc/Cargo.toml             progconc/Cargo.toml
COPY daemons/Cargo.toml              daemons/Cargo.toml
COPY threads/Cargo.toml              threads/Cargo.toml
COPY inotify/Cargo.toml              inotify/Cargo.toml
COPY svipc/Cargo.toml                svipc/Cargo.toml
COPY svmsg/Cargo.toml                svmsg/Cargo.toml
COPY svsem/Cargo.toml                svsem/Cargo.toml
COPY svshm/Cargo.toml                svshm/Cargo.toml
COPY pmsg/Cargo.toml                 pmsg/Cargo.toml
COPY psem/Cargo.toml                 psem/Cargo.toml
COPY pshm/Cargo.toml                 pshm/Cargo.toml
COPY loginacct/Cargo.toml            loginacct/Cargo.toml
COPY tty/Cargo.toml                  tty/Cargo.toml
COPY pty/Cargo.toml                  pty/Cargo.toml
COPY shlibs/Cargo.toml               shlibs/Cargo.toml
COPY cap/Cargo.toml                  cap/Cargo.toml
COPY seccomp/Cargo.toml              seccomp/Cargo.toml
COPY namespaces/Cargo.toml           namespaces/Cargo.toml
COPY cgroups/Cargo.toml              cgroups/Cargo.toml
COPY filesys/Cargo.toml              filesys/Cargo.toml
COPY vdso/Cargo.toml                 vdso/Cargo.toml

# Create minimal placeholder sources so `cargo fetch` can resolve workspace members.
# tlpi_common is a lib crate; all others are binary-only crates.
RUN mkdir -p tlpi_common/src && echo "pub fn _stub() {}" > tlpi_common/src/lib.rs && \
    for m in getopt fileio filebuff filelock files dirs_links xattr syslim mmap \
              memalloc vmem proc proccred users_groups procexec sysinfo signals time \
              timers pgsjc altio acl io_uring sockets pipes pidfd procpri procres \
              progconc daemons threads inotify svipc svmsg svsem svshm pmsg psem \
              pshm loginacct tty pty shlibs cap seccomp namespaces cgroups filesys vdso; do \
        mkdir -p ${m}/src/bin && \
        echo 'fn main() {}' > ${m}/src/bin/stub.rs; \
    done

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    /usr/local/cargo/bin/cargo fetch

# ── Stage 3: full test runner ──────────────────────────────────────────────────
FROM base AS tester
WORKDIR /workspace
COPY . /workspace/

# Verify the workspace compiles (catches broken imports before test run).
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/workspace/target \
    /usr/local/cargo/bin/cargo check --workspace

# Default: run non-destructive unit tests with structured JSON output.
# Override CMD to run privileged tests when launching with --privileged.
CMD ["/usr/local/cargo/bin/cargo", "nextest", "run", "--workspace", \
     "--message-format=libtest-json"]
