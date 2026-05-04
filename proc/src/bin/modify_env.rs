//! TLPI §6.4 — Modify the process environment: `setenv(3)`, `unsetenv(3)`.
//!
//! `setenv(3)` modifies the in-process copy of the environment. Changes are
//! inherited by child processes through `fork(2)` and `execve(2)`. In Rust,
//! `std::env::set_var` is `unsafe` in edition 2024 because concurrent reads of
//! `environ` from other threads would cause a data race; it is safe only when
//! the program is single-threaded or the caller holds an appropriate lock.
//! The environment is process-private — changes here do not affect the parent.
//!
//! Key syscalls: `setenv(3)`, `unsetenv(3)`, `getenv(3)`.
//!
//! Usage: `modify_env KEY=VALUE...`
use anyhow::{Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} KEY=VALUE...", args[0]);

    for spec in &args[1..] {
        if let Some((key, val)) = spec.split_once('=') {
            // Rust 2024 makes `set_var` unsafe because the underlying `setenv(3)`
            // is not thread-safe: it may realloc `environ`, invalidating pointers
            // held by other threads calling `getenv(3)` concurrently.
            // SAFETY: this binary is intentionally single-threaded.
            unsafe { std::env::set_var(key, val) };
            println!("set {key}={val}");
        } else {
            bail!("expected KEY=VALUE, got {spec:?}");
        }
    }

    println!("\nCurrent environment:");
    for (k, v) in std::env::vars() {
        println!("  {k}={v}");
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
