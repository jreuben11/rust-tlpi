//! TLPI §7.1 — Program break (`sbrk(2)`) and heap growth.
//!
//! In C, `malloc`/`free` adjust the program break via `brk(2)`/`sbrk(2)`.
//! Rust uses the system allocator (jemalloc/mimalloc/ptmalloc2) which also
//! calls `brk`. We demonstrate the concept using `libc::sbrk` directly.
//!
//! Usage: `free_and_sbrk` [num-allocs [block-size [free-step [start-free [end-free]]]]]
use anyhow::Result;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let num_allocs: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let block_size: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4096);
    let free_step: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let start_free: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let end_free: usize = args
        .get(5)
        .and_then(|s| s.parse().ok())
        .unwrap_or(num_allocs);

    // SAFETY: sbrk(0) reads the current program break without modifying it.
    let initial_brk = unsafe { libc::sbrk(0) };
    println!("Initial program break: {initial_brk:p}");

    let mut ptrs: Vec<*mut libc::c_void> = Vec::with_capacity(num_allocs);
    for _ in 0..num_allocs {
        // SAFETY: malloc returns null on failure; we check below.
        let p = unsafe { libc::malloc(block_size) };
        anyhow::ensure!(!p.is_null(), "malloc failed");
        ptrs.push(p);
    }

    // SAFETY: sbrk(0) read-only.
    let after_alloc = unsafe { libc::sbrk(0) };
    println!("After {num_allocs} × {block_size}B allocs: {after_alloc:p}");

    let delta = after_alloc as isize - initial_brk as isize;
    println!("Heap grew by ~{delta} bytes");

    for i in (start_free..end_free).step_by(free_step) {
        // SAFETY: ptr was returned by malloc above and not yet freed.
        unsafe { libc::free(ptrs[i]) };
    }

    // SAFETY: sbrk(0) read-only.
    let after_free = unsafe { libc::sbrk(0) };
    println!("After freeing [{start_free}..{end_free}) every {free_step}: break = {after_free:p}");
    println!("Note: libc may or may not release pages back to OS via brk(2)");

    // Prevent double-free: clear freed pointers.
    for i in (start_free..end_free).step_by(free_step) {
        ptrs[i] = std::ptr::null_mut();
    }
    for p in ptrs.into_iter().filter(|p| !p.is_null()) {
        // SAFETY: only non-null, non-freed pointers remain.
        unsafe { libc::free(p) };
    }

    Ok(())
}
