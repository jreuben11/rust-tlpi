//! TLPI §6.3 — Print environment variables and command-line arguments.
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
