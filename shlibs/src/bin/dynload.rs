//! TLPI §42.1 — Dynamic loading with `dlopen`/`dlsym`/`dlclose` (`libloading`).
//!
//! Demonstrates opening a shared library at runtime, resolving a symbol by
//! name, calling it, and closing the handle.  This mirrors the traditional
//! `dlopen(3)` / `dlsym(3)` / `dlclose(3)` C workflow: the library is not
//! listed in the link command; all resolution happens at run time.
//!
//! The `libloading` crate wraps this safely: `Library::new` calls `dlopen`,
//! `Library::get` calls `dlsym` (with type safety via a function pointer
//! type parameter), and dropping the `Library` calls `dlclose`.
//!
//! Usage: `dynload <lib> <func> <float-arg>`
//! Example: `dynload libm.so.6 cos 0.0`
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        bail!("Usage: {} <lib> <func> <float-arg>", args[0]);
    }
    let lib_path = &args[1];
    let func_name = &args[2];
    let arg: f64 = args[3].parse().context("parse float arg")?;

    // SAFETY: loaded library must export a C-compatible symbol with signature `fn(f64) -> f64`.
    let lib = unsafe { libloading::Library::new(lib_path) }
        .with_context(|| format!("dlopen {lib_path}"))?;

    // SAFETY: symbol must exist with the declared type; caller verifies via argument.
    let func: libloading::Symbol<unsafe extern "C" fn(f64) -> f64> =
        unsafe { lib.get(func_name.as_bytes()) }.with_context(|| format!("dlsym {func_name}"))?;

    // SAFETY: calling an extern "C" fn through a valid symbol pointer.
    let result = unsafe { func(arg) };
    println!("{func_name}({arg}) = {result}");

    // `lib` is dropped here, which calls dlclose(3).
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
    #[test]
    fn test_dynload_libm_cos() {
        // SAFETY: libm.so.6 is a system library; cos is a standard C function.
        let lib = unsafe { libloading::Library::new("libm.so.6") }.expect("libm");
        let cos: libloading::Symbol<unsafe extern "C" fn(f64) -> f64> =
            unsafe { lib.get(b"cos") }.expect("cos");
        let result = unsafe { cos(0.0_f64) };
        assert!(
            (result - 1.0_f64).abs() < 1e-10,
            "cos(0) should be 1.0, got {result}"
        );
    }

    #[test]
    fn test_dynload_missing_symbol_errors() {
        // SAFETY: libm.so.6 exists; __no_such_function definitely doesn't.
        let lib = unsafe { libloading::Library::new("libm.so.6") }.expect("libm");
        let result: Result<libloading::Symbol<unsafe extern "C" fn() -> ()>, _> =
            unsafe { lib.get(b"__no_such_function_xyz") };
        assert!(result.is_err(), "missing symbol should return Err");
    }
}
