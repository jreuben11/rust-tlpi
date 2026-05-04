//! TLPI §6.3 — Print virtual addresses of process memory segments.
//!
//! A Linux process's virtual address space is divided into regions (segments):
//! text (executable code), initialized data, BSS (zero-initialized globals),
//! heap (dynamic allocations), and stack (local variables). In C, linker
//! symbols like `etext`, `edata`, and `end` mark segment boundaries. Rust
//! approximates this by taking addresses of statics (data/BSS), a function
//! pointer (text), a local variable (stack), and a `Box` allocation (heap).
//! Compare the addresses printed here against `/proc/self/maps` to see the
//! kernel's view of the same segments.
//!
//! Key concept: virtual address space layout, `/proc/self/maps`.
use std::ptr::addr_of;

// Non-zero initializer → placed in the `.data` section (initialized data segment).
static GLOBAL_INIT: i32 = 42;
// Zero initializer → placed in `.bss` (Block Started by Symbol), which the
// kernel zero-fills at load time and does not occupy space in the ELF file.
static GLOBAL_UNINIT: i32 = 0;

fn main() {
    let stack_var: i32 = 0;
    let heap_val = Box::new(0i32);

    println!("Segment addresses:");
    println!("  text (fn ptr):   {:p}", main as *const ());
    println!("  data (init):     {:p}", addr_of!(GLOBAL_INIT));
    println!("  BSS  (uninit):   {:p}", addr_of!(GLOBAL_UNINIT));
    println!("  stack:           {:p}", addr_of!(stack_var));
    println!("  heap:            {:p}", heap_val.as_ref());
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_segment_addresses_distinct() {
        let stack_var: i32 = 0;
        let heap_val = Box::new(0i32);
        let stack_addr = std::ptr::addr_of!(stack_var) as usize;
        let heap_addr = std::ptr::from_ref::<i32>(heap_val.as_ref()) as usize;
        assert_ne!(stack_addr, heap_addr);
    }
}
