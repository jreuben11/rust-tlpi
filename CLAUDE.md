# rust-tlpi

Rust ports of all example programs from "The Linux Programming Interface" (Kerrisk, 2010),
updated to cover Linux APIs through 6.x. Primary syscall layer is `rustix`; see `plan.md`
for full crate selection rationale and the per-directory implementation checklist.

## Build

```bash
cargo build --workspace          # build all members
cargo build -p fileio            # build one workspace member
cargo run -p fileio --bin copy -- src dst   # run a specific binary
```

## Mandatory checks before every commit

Run all four in order — each must pass cleanly:

```bash
cargo fmt --all -- --check       # formatting (fail on any diff)
cargo clippy --workspace --all-targets --all-features -- -D warnings   # lint (zero warnings)
cargo test --workspace           # all tests
cargo build --workspace          # ensure nothing is broken after the above
```

A single convenience alias (add to `.cargo/config.toml`):

```toml
[alias]
check-all = "fmt --all -- --check && clippy --workspace --all-targets --all-features -- -D warnings && test --workspace"
```

## Formatting

- Use `cargo fmt` (rustfmt with default settings). No custom `rustfmt.toml` unless the whole
  team agrees.
- Max line length: 100 characters (set in `rustfmt.toml` if needed: `max_width = 100`).
- Imports: `use` groups in order — std, external crates, crate-local — separated by blank lines.
  `rustfmt` enforces this automatically with `imports_granularity = "Module"`.

## Clippy

All clippy warnings are errors (`-D warnings`). Do not use `#[allow(...)]` to silence a
warning unless:
1. There is a concrete reason the lint is a false positive for this specific case.
2. The allow attribute has an inline comment explaining why.

Preferred clippy lints to enable in `Cargo.toml` (workspace level):

```toml
[workspace.lints.clippy]
pedantic = "warn"
nursery   = "warn"
```

## Testing conventions

### Unit tests

Place unit tests in a `#[cfg(test)]` module at the bottom of the file they test.

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_something() { ... }
}
```

### Integration tests

Place in `tests/` within each workspace member. Name the file after the binary it tests.

### Destructive tests

Any test that touches the real filesystem, processes, mounts, or IPC must be `#[ignore]`
by default and gated behind the `TLPI_ALLOW_DESTRUCTIVE` environment variable:

```rust
#[test]
#[ignore = "requires isolated container; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_fork_bomb_cgroup_limit() {
    assert!(std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a container");
    // ...
}
```

Run destructive tests explicitly:

```bash
TLPI_ALLOW_DESTRUCTIVE=1 cargo test --workspace -- --include-ignored
```

### Temp files

Every test that creates files must use the `tempfile` crate. Never hardcode paths under
`/tmp` or accept bare user-supplied paths without validation.

```rust
let dir = tempfile::tempdir()?;
let path = dir.path().join("testfile");
```

## Error handling

- Use `?` propagation everywhere. No `.unwrap()` or `.expect()` in library or binary code
  outside of tests and `main()` setup.
- In `main()`, return `Result<(), Box<dyn std::error::Error>>` and let errors bubble.
- For programs that need custom exit codes on error (matching the C originals), use:

```rust
fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
```

- Map `rustix` errors with `?`; they implement `std::error::Error` directly.
- Map `nix` errors similarly; they are `nix::Error` which implements `std::error::Error`.

## Safety and `unsafe`

- `unsafe` blocks must have a comment on the line immediately above explaining the invariant
  that makes the block safe.
- Never use `unsafe` to silence a compiler error — investigate the root cause first.
- Examples that inherently require `unsafe` (vfork, raw BPF, vDSO) are the exception;
  keep the `unsafe` surface as small as possible.

## Comments

Write comments only when the *why* is non-obvious. Do not narrate what the code does —
the code does that. One short line maximum.

Good:

```rust
// O_CLOEXEC avoids a race between open() and execve() in multi-threaded code.
let fd = rustix::fs::open(path, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
```

Bad:

```rust
// Open the file in read-only mode with close-on-exec flag set.
let fd = rustix::fs::open(path, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
```

## Binary naming

Each binary name matches the C source basename exactly (snake_case where the C file uses
underscores, preserved as-is otherwise). Defined in `Cargo.toml`:

```toml
[[bin]]
name = "seek_io"
path = "src/bin/seek_io.rs"
```

## Workspace structure

```
rust-tlpi/
  Cargo.toml              # workspace root — lists all members
  Cargo.lock              # committed (this is an application workspace)
  .cargo/config.toml      # alias definitions
  tlpi_common/            # shared utility crate (error helpers, arg parsers, etc.)
    Cargo.toml
    src/lib.rs
  fileio/
    Cargo.toml
    src/bin/
      copy.rs
      seek_io.rs
      ...
  signals/
    Cargo.toml
    src/bin/
      t_kill.rs
      ...
  ...
```

Each workspace member is a Cargo package with `edition = "2021"` and inherits
dependencies from the workspace root:

```toml
# rust-tlpi/Cargo.toml (workspace root)
[workspace]
members  = ["tlpi_common", "fileio", "signals", ...]
resolver = "2"

[workspace.dependencies]
rustix      = { version = "1", features = ["all-apis"] }
nix         = "0.29"
libc        = "0.2"
tempfile    = "3"
# ... (see plan.md for full list)

[workspace.lints.rust]
unsafe_op_in_unsafe_fn = "warn"

[workspace.lints.clippy]
pedantic = "warn"
nursery  = "warn"
```

Each member inherits:

```toml
# fileio/Cargo.toml
[package]
name    = "fileio"
version = "0.1.0"
edition = "2021"

[dependencies]
rustix       = { workspace = true }
tlpi_common  = { path = "../tlpi_common" }

[dev-dependencies]
tempfile = { workspace = true }

[lints]
workspace = true
```

## rust-analyzer

No special configuration needed beyond a standard workspace. If `rust-analyzer` does not
pick up all members, ensure `Cargo.toml` at the workspace root is in the project root and
that the IDE is opened at `rust-tlpi/`, not at the parent `tlpi-dist/`.

Recommended VS Code settings (`.vscode/settings.json` inside `rust-tlpi/`):

```json
{
  "rust-analyzer.cargo.features": "all",
  "rust-analyzer.check.command": "clippy",
  "rust-analyzer.check.extraArgs": ["--", "-D", "warnings"],
  "editor.formatOnSave": true,
  "[rust]": {
    "editor.defaultFormatter": "rust-lang.rust-analyzer"
  }
}
```

## Guardrail categories (from plan.md)

- `[A]` — requires container/namespace isolation; gate with `TLPI_ALLOW_DESTRUCTIVE=1`
- `[B]` — must use `tempfile` crate; never accept bare paths from the user
- `[C]` — signal/process operations; require explicit PID/signal as CLI arg
- `[D]` — POSIX IPC objects; prefix names with `/tlpi-test-{pid}-` to avoid collisions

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
| Temp files/dirs in tests | `tempfile` |
| Anything else | `libc` (escape hatch) |
