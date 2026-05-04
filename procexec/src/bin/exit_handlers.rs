//! TLPI §25.1 — Exit handlers: `atexit(3)` / `on_exit(3)` via Rust `Drop`.
//!
//! In C, `atexit(3)` registers functions called in LIFO order on normal process
//! exit (i.e., when `main` returns, or `exit(3)` is called — but NOT `_exit(2)`
//! or signal termination). Rust's idiomatic equivalent is the `Drop` trait:
//! values are dropped in reverse declaration order when they go out of scope.
//!
//! Key differences to highlight:
//!
//! - Destructors run on normal `return` from `main()`.
//! - `std::process::exit()` calls libc `exit()` which runs C atexit handlers,
//!   but does **not** run Rust destructors (Drop is never called).
//! - `libc::_exit()` bypasses all cleanup — no C atexit, no Rust Drop.
//!
//! This binary creates three handler structs and returns from `main` normally,
//! showing that Rust drops them in reverse order. A second run with `--no-drop`
//! calls `std::process::exit()` directly to show that Drop is skipped.
//!
//! Key functions: `atexit(3)` (via `Drop`), `exit(3)`, `_exit(2)`.
//!
//! Usage: `exit_handlers [--no-drop]`

struct Handler {
    name: &'static str,
}

impl Drop for Handler {
    fn drop(&mut self) {
        println!("exit handler '{}' called", self.name);
    }
}

fn run(use_exit: bool) {
    // Handlers are dropped in reverse order of declaration.
    let _h1 = Handler { name: "first" };
    let _h2 = Handler { name: "second" };
    let _h3 = Handler { name: "third" };

    println!("Registered three exit handlers");

    if use_exit {
        // std::process::exit() bypasses Rust's Drop — no handler is called.
        println!("Calling std::process::exit(2) — Drop will NOT run");
        std::process::exit(2);
    }

    println!("Returning from main — Drop will run in LIFO order");
    // _h3 drops, then _h2, then _h1 as the function returns.
}

fn main() {
    let use_exit = std::env::args().any(|a| a == "--no-drop");
    run(use_exit);
}
