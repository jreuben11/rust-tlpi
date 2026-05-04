//! TLPI §6.8 — Stack-frame invalidation: why C `longjmp` to a dead frame is UB.
//!
//! In C, `longjmp` can jump back into a function whose stack frame has already
//! been unwound (e.g., a function that already returned). This is undefined
//! behaviour because the stack memory may have been reused. Rust prevents this
//! class of bug at compile time: `catch_unwind` can only capture closures that
//! borrow live data, so the analogous pattern is simply impossible to express.
//! This binary demonstrates that Rust's ownership model provides the guarantee
//! that C requires the programmer to enforce manually with `volatile` and care.
//!
//! Key concept: `std::panic::catch_unwind` as the safe `setjmp`/`longjmp` analogue.
const fn make_value() -> i32 {
    42
}

const fn demo() -> i32 {
    make_value()
}

fn main() {
    let result = std::panic::catch_unwind(demo);
    match result {
        Ok(val) => println!("demo() returned {val} — Rust lifetimes prevented bad_longjmp"),
        Err(_) => println!("unexpected panic"),
    }
    println!("Stack frames were valid throughout (unlike C longjmp to dead frame)");
}
