//! TLPI §6.8 — Non-local goto: `panic!` + `catch_unwind` as `setjmp`/`longjmp` analogue.
//!
//! C's `setjmp(3)`/`longjmp(3)` allow execution to jump back to a saved point
//! across multiple stack frames, bypassing normal return flow. The equivalent
//! safe Rust mechanism is `std::panic::catch_unwind`: the closure body can
//! `panic!` at any depth, and execution resumes after `catch_unwind`. Unlike
//! `longjmp`, Rust's panic unwind properly runs destructors (`Drop`), so there
//! are no resource leaks. Non-`unwind`-safe types are rejected at compile time.
//!
//! Key concept: `std::panic::catch_unwind`, stack unwinding, `setjmp`/`longjmp`.
use std::panic;

fn inner(n: i32) {
    println!("inner: n={n}");
    // When `n` reaches 0 this `assert!` panics, unwinding back to the
    // `catch_unwind` frame — analogous to `longjmp` jumping to `setjmp`.
    assert!(n != 0, "simulated longjmp: n reached zero");
    inner(n - 1);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let depth: i32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3);

    println!("Calling inner({depth}) inside catch_unwind");
    let result = panic::catch_unwind(|| inner(depth));

    match result {
        Ok(()) => println!("inner returned normally"),
        Err(e) => {
            let msg = e
                .downcast_ref::<&str>()
                .copied()
                .unwrap_or("(non-string panic)");
            println!("Caught panic (longjmp analogue): {msg}");
        }
    }
    println!("Continuing after catch_unwind");
}
