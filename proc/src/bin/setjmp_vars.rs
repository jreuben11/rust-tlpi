//! TLPI §6.8 — Volatile variable semantics around `longjmp`: Rust analogue.
//!
//! In C, the compiler may keep local variables in registers rather than on the
//! stack. After `longjmp(3)`, the CPU register file is restored to its state
//! at `setjmp(3)`, so any register-held variable that changed between the two
//! calls appears to be "clobbered". Declaring the variable `volatile` forces
//! it onto the stack, preventing clobbering. Rust's ownership model moves or
//! borrows values correctly through `catch_unwind` without any `volatile`
//! annotation because the compiler does not make the same register-vs-stack
//! tradeoff across unwind boundaries.
//!
//! Key concept: C `volatile` qualifier, register clobbering, `longjmp(3)`.
//!
//! Usage: `setjmp_vars`
fn main() {
    let mut counter = 0u32;

    // `AssertUnwindSafe` is needed because `counter` is a `&mut u32` reference
    // captured by the closure; the compiler cannot automatically verify it is
    // unwind-safe, but we know the closure only modifies a simple integer.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        counter += 1;
        // Panic here unwinds back to `catch_unwind`; in C, a `longjmp` here
        // could leave `counter` in a stale register value if not `volatile`.
        assert!(counter >= 3, "retry");
        counter
    }));

    // In C this would demonstrate clobbering; in Rust counter is always valid.
    println!("counter after catch_unwind: {counter}");
    let result_str = result.map_or_else(|_| "Err(panic)".to_owned(), |v| format!("Ok({v})"));
    println!("result: {result_str}");
    println!("(No clobbering — Rust's ownership model prevents the C volatile problem)");
}
