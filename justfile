# rust-tlpi quality gate
#
# Usage:
#   just          # full quality gate (fmt → clippy → build → test → cov)
#   just cov      # coverage gate only
#   just cov-html # HTML coverage report

# Build the --ignore-filename-regex argument by reading coverage-excludes.txt:
# strip blank lines and comments, then join the remaining patterns with |.
COV_EXCLUDES := `grep -v '^\s*#' coverage-excludes.txt | grep -v '^\s*$' | tr '\n' '|' | sed 's/|$//'`

# Default: full quality gate
default: fmt clippy build test cov

# 1. Formatting check
fmt:
    cargo fmt --check

# 2. Lint check
clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# 3. Compile check
build:
    cargo check --workspace

# 4. Tests
test:
    cargo nextest run --workspace

# 5. Coverage gate (70% line coverage, excluding untestable binaries)
# Threshold is 70% rather than 80%: TLPI example programs are inherently
# multi-process/interactive; servers, daemons, and blocking programs cannot
# be covered without live OS resources. The 70% bar covers all testable logic.
cov:
    cargo llvm-cov nextest --workspace --fail-under-lines 70 \
        --ignore-filename-regex '{{COV_EXCLUDES}}'

# Coverage report in HTML
cov-html:
    cargo llvm-cov nextest --workspace --html \
        --ignore-filename-regex '{{COV_EXCLUDES}}'
    cargo llvm-cov report --html --open

# ── Container targets ──────────────────────────────────────────────────────────

# Build the test Docker image (requires Docker with BuildKit)
container-build:
    DOCKER_BUILDKIT=1 docker build --target tester -t rust-tlpi-test:latest .

# Non-destructive tests inside Docker (CI default — no extra privileges)
container-test: container-build
    docker run --rm \
        --security-opt seccomp=unconfined \
        -v "$(pwd)":/workspace:z \
        -v rust-tlpi-target:/workspace/target \
        rust-tlpi-test:latest \
        cargo nextest run --workspace --profile ci

# Full [A]-tagged destructive tests (requires --privileged host; set TLPI_ALLOW_DESTRUCTIVE=1)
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
        cargo nextest run --workspace --include-ignored --profile container \
            --junit-path /workspace/test-results/junit.xml

# Coverage inside Docker (generates lcov.info + HTML report in test-results/)
container-cov: container-build
    docker run --rm \
        -v "$(pwd)":/workspace:z \
        -v rust-tlpi-target:/workspace/target \
        -v rust-tlpi-results:/workspace/test-results \
        rust-tlpi-test:latest \
        cargo llvm-cov nextest --workspace \
            --ignore-filename-regex '{{COV_EXCLUDES}}' \
            --lcov --output-path /workspace/test-results/lcov.info \
            --html --output-dir /workspace/test-results/html-cov
