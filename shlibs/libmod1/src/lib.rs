//! TLPI §42.1 — Shared library module 1 (`libmod1`).
//!
//! Exports a single C-callable function `x1` for use by the `prog` dlopen demo.
//! Demonstrates that cdylib crates can be loaded at runtime by `libloading`.

/// Exported C symbol loaded by `prog` via `libloading::Library::get`.
///
/// # Safety
/// Called from C ABI — caller must pass a valid pointer or use the Rust wrapper.
#[unsafe(no_mangle)]
pub extern "C" fn x1() {
    println!("[libmod1] x1() called");
}
