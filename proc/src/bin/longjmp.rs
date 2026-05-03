/// TLPI §6.8 — Non-local goto analogue: `panic!` + `catch_unwind`.
///
/// Rust does not have `setjmp`/`longjmp`, but `std::panic::catch_unwind`
/// provides non-local exit from a closure — the closest safe analogue.
use std::panic;

fn inner(n: i32) {
    println!("inner: n={n}");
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
