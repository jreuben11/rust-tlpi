//! TLPI §6.1 — Echo `argv` without a trailing newline.
//!
//! The kernel passes command-line arguments to a process through the `argv`
//! array supplied to `execve(2)`. `argv[0]` is conventionally the program
//! name; actual arguments start at `argv[1]`. This binary prints all
//! arguments joined by spaces with no trailing newline, matching the behaviour
//! of `/bin/echo -n` and illustrating how `argv` is accessed in Rust via
//! `std::env::args()`.
//!
//! Key concept: `argv`, `execve(2)` argument passing.
//!
//! Usage: `necho [arg...]`
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    print!("{}", args.join(" "));
}
