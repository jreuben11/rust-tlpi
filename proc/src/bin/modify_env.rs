/// TLPI §6.4 — `setenv`/`unsetenv`/`getenv` equivalents via `std::env`.
///
/// Usage: `modify_env KEY=VALUE...` — set variables then print them.
use anyhow::{Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} KEY=VALUE...", args[0]);

    for spec in &args[1..] {
        if let Some((key, val)) = spec.split_once('=') {
            // SAFETY: this binary is intentionally single-threaded; set_var is
            // safe when no other threads are reading the environment concurrently.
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
