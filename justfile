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
