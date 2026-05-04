//! TLPI §6.6 / §27 — Simple argv printer, used as a target for exec demos.
//!
//! `necho` is a minimal tool that prints each element of `argv` on its own line.
//! It is commonly used as the target binary in TLPI exec examples: running
//! `execle(path_to_necho, ...)` lets you verify exactly what `argv[0]`, `argv[1]`,
//! … the exec family passed to the new process image.
//!
//! Usage: `necho_argv [args...]`
fn main() {
    for (i, arg) in std::env::args().enumerate() {
        println!("argv[{i}] = {arg}");
    }
}
