/// TLPI §6.3 — Print addresses of BSS/data/text/stack/heap segments.
///
/// In Rust, the equivalents of C segment symbols are approximated via
/// references to static/global variables, the stack, and Box (heap).
use std::ptr::addr_of;

static GLOBAL_INIT: i32 = 42;   // initialised data segment
static GLOBAL_UNINIT: i32 = 0;  // BSS (zero-initialised)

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
