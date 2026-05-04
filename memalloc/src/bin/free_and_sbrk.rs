//! TLPI §7.1 — Program break (`sbrk(2)`) and heap growth/shrinkage.
//!
//! The *program break* is the virtual address just past the end of the BSS segment.
//! `brk(2)` sets it to an absolute address; `sbrk(2)` adjusts it by a delta.
//! `malloc` expands the program break when the free list is exhausted; `free` may
//! call `brk` to contract it if the top block is freed (glibc does this only when
//! the top-of-heap free block exceeds `M_TRIM_THRESHOLD`, default 128 KiB).
//! Rust's global allocator follows the same underlying `brk`/`mmap` strategy.
//! Key insight demonstrated: freeing individual blocks in the middle of the heap
//! does NOT lower the program break — only freeing the topmost block can do so.
//!
//! Usage: `free_and_sbrk [num-allocs [block-size [free-step [start-free [end-free]]]]]`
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

    // sbrk(0) returns the current program break without changing it — a portable way to
    // observe heap growth before and after allocations.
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

    // The delta typically exceeds num_allocs*block_size because malloc adds metadata headers
    // and may over-allocate to align to page boundaries or fill glibc's internal arenas.
    let delta = after_alloc as isize - initial_brk as isize;
    println!("Heap grew by ~{delta} bytes");

    for i in (start_free..end_free).step_by(free_step) {
        // SAFETY: ptr was returned by malloc above and not yet freed.
        unsafe { libc::free(ptrs[i]) };
    }

    // SAFETY: sbrk(0) read-only.
    let after_free = unsafe { libc::sbrk(0) };
    println!("After freeing [{start_free}..{end_free}) every {free_step}: break = {after_free:p}");
    // glibc returns pages to the OS only when the contiguous free block at the heap top
    // exceeds M_TRIM_THRESHOLD; freeing scattered interior blocks cannot lower the break.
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
