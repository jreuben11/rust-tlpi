/// TLPI §6.8 — Volatile variable semantics around `longjmp` (Rust analogue).
///
/// In C, non-volatile locals may be clobbered after longjmp. In Rust,
/// `catch_unwind` does not have this problem: captured variables are
/// moved/borrowed correctly by the type system.
fn main() {
    let mut counter = 0u32;

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        counter += 1;
        assert!(counter >= 3, "retry");
        counter
    }));

    // In C this would demonstrate clobbering; in Rust counter is always valid.
    println!("counter after catch_unwind: {counter}");
    let result_str = result.map_or_else(|_| "Err(panic)".to_owned(), |v| format!("Ok({v})"));
    println!("result: {result_str}");
    println!("(No clobbering — Rust's ownership model prevents the C volatile problem)");
}
