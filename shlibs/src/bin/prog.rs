//! TLPI §42.1 — Runtime dynamic loading of shared libraries via `dlopen(3)` `[B]`.
//!
//! Demonstrates loading two shared libraries (`libmod1.so` / `libmod2.so`) at
//! runtime using `libloading`, resolving C symbols by name, and calling them.
//! This mirrors the canonical TLPI `prog` example that loads `libfoo.so` and
//! `libbar.so` to show `dlopen` / `dlsym` / `dlclose` semantics.
//!
//! The libraries are built as separate cdylib workspace members (`shlibs/libmod1`
//! and `shlibs/libmod2`); their `.so` files are placed in `target/debug/` or
//! `target/release/` by Cargo.  Pass the directory containing the `.so` files as
//! the first argument (use the Cargo target directory when running manually).
//!
//! `[B]` — loads shared libraries from a caller-supplied directory; library
//! paths are never accepted from untrusted input.
//!
//! Usage: `prog <libdir>`
//! Example: `prog target/debug`
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <libdir>", args[0]);
    }
    let libdir = std::path::Path::new(&args[1]);

    // Load libmod1.so and call x1().
    let lib1_path = libdir.join("libmod1.so");
    println!("Loading {}", lib1_path.display());
    // SAFETY: libmod1 is a trusted cdylib built from this workspace; its
    // constructor side-effects are limited to println in x1().
    let lib1 = unsafe { libloading::Library::new(&lib1_path) }
        .with_context(|| format!("dlopen {}", lib1_path.display()))?;
    // SAFETY: x1 is a `#[no_mangle] extern "C" fn()` — zero-sized fn pointer,
    // correct ABI, no pointer args.
    let x1: libloading::Symbol<unsafe extern "C" fn()> =
        unsafe { lib1.get(b"x1\0") }.context("dlsym x1")?;
    print!("Calling x1: ");
    // SAFETY: x1 has no arguments and no unsafe preconditions beyond the dlopen safety above.
    unsafe { x1() };

    // Load libmod2.so and call x2().
    let lib2_path = libdir.join("libmod2.so");
    println!("Loading {}", lib2_path.display());
    // SAFETY: same trust assumptions as lib1.
    let lib2 = unsafe { libloading::Library::new(&lib2_path) }
        .with_context(|| format!("dlopen {}", lib2_path.display()))?;
    // SAFETY: x2 is a `#[no_mangle] extern "C" fn()`.
    let x2: libloading::Symbol<unsafe extern "C" fn()> =
        unsafe { lib2.get(b"x2\0") }.context("dlsym x2")?;
    print!("Calling x2: ");
    // SAFETY: x2 has no arguments and no unsafe preconditions.
    unsafe { x2() };

    // Libraries are unloaded (dlclose) when lib1/lib2 drop here (Symbol borrows lib1/lib2).
    println!("Libraries unloaded.");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn test_libdir_must_exist_check() {
        // Verify that a nonexistent libdir produces a useful error.
        let path = Path::new("/nonexistent/libdir/libmod1.so");
        let result = unsafe { libloading::Library::new(path) };
        assert!(result.is_err(), "loading from nonexistent path must fail");
    }

    #[test]
    fn test_lib_load_and_call() {
        // Locate the Cargo target directory relative to this manifest.
        // In a `cargo test` context, `CARGO_MANIFEST_DIR` points to shlibs/.
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let target_debug = Path::new(manifest_dir).join("../../target/debug");
        let lib1_path = target_debug.join("libmod1.so");

        // Skip the test if the .so has not been built yet.
        if !lib1_path.exists() {
            eprintln!("Skipping test: {lib1_path:?} not built yet (run `cargo build -p libmod1`)");
            return;
        }

        // SAFETY: libmod1 is a trusted cdylib from this workspace.
        let lib = unsafe { libloading::Library::new(&lib1_path) }.expect("libmod1.so must load");
        // SAFETY: x1 is a `#[no_mangle] extern "C" fn()`.
        let x1: libloading::Symbol<unsafe extern "C" fn()> =
            unsafe { lib.get(b"x1\0") }.expect("x1 symbol must exist");
        // SAFETY: x1 has no args and no unsafe preconditions.
        unsafe { x1() };
    }
}
