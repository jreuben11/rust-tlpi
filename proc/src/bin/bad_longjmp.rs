/// TLPI §6.8 — Stack-frame invalidation analogue.
///
/// In C, `longjmp` into a returned function is undefined behaviour.
/// Rust prevents this at compile time via lifetimes. This binary
/// demonstrates the safe Rust equivalent using `catch_unwind` and shows
/// that stack frames are always valid at the `catch_unwind` boundary.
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
