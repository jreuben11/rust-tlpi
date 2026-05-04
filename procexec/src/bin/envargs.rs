//! TLPI §6.3 — Print `argv` and environment as received by the process.
//!
//! When the kernel runs `execve(2)`, it places `argv` and `envp` on the new
//! process's stack before transferring control to the entry point. This binary
//! is designed to be exec'd by another program (e.g., `t_execve`) so you can
//! observe exactly which arguments and environment variables were passed through
//! the exec boundary. It mirrors the C `envargs.c` program used as the
//! exec target in TLPI §6.3 and §27.2.
//!
//! Key concept: `argv` / `envp` as passed by `execve(2)`.
//!
//! Usage: `envargs [arg...]` or exec'd by another binary
fn main() {
    let args: Vec<String> = std::env::args().collect();
    println!("=== Arguments ({}) ===", args.len());
    for (i, a) in args.iter().enumerate() {
        println!("  argv[{i}] = {a}");
    }

    println!("=== Environment ===");
    for (key, val) in std::env::vars() {
        println!("  {key}={val}");
    }
}
