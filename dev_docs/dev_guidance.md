# Development Guidance — rust-tlpi

Project workflow, commands, quality gates, testing conventions, and commit discipline.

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

Coverage exclusions are maintained in `coverage-excludes.txt` — one regex
pattern per line, with `#` comments explaining the category. The justfile
reads that file and passes it to `--ignore-filename-regex`. When adding a
new untestable binary, add it there rather than here.

---

## Guardrail categories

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
  justfile                # quality-gate recipes (reads coverage-excludes.txt)
  coverage-excludes.txt   # one regex pattern per line; read by justfile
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
