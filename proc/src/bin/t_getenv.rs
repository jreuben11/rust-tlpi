/// TLPI §6.3 — `getenv(3)` thread-safety caveat.
///
/// In Rust, `std::env::var` returns an owned `String` so it does not suffer
/// from the C `getenv` race (returned pointer becomes invalid after next call).
/// This binary illustrates the safe pattern.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    for name in args.iter().skip(1) {
        match std::env::var(name) {
            Ok(val) => println!("{name}={val:?}"),
            Err(_) => println!("{name} is not set"),
        }
    }
    if args.len() == 1 {
        println!("Usage: {} VAR...", args[0]);
    }
}
