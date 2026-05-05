//! TLPI §42.1 — Shared library module 2 (`libmod2`).
//!
//! Exports a single C-callable function `x2` for use by the `prog` dlopen demo.
//! Demonstrates that cdylib crates can be loaded at runtime by `libloading`.

/// Exported C symbol loaded by `prog` via `libloading::Library::get`.
///
/// # Safety
/// Called from C ABI — caller must pass a valid pointer or use the Rust wrapper.
#[unsafe(no_mangle)]
pub extern "C" fn x2() {
    println!("[libmod2] x2() called");
}
