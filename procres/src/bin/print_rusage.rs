//! TLPI §36.2 exercise — Display resource usage of the current process.
//!
//! `getrusage(2)` with `RUSAGE_SELF` fills a `rusage` struct with accounting
//! data for the calling process: CPU time consumed (user and system), memory
//! usage (max RSS), page fault counts, I/O operations, and voluntary/involuntary
//! context switch counts. These counters are maintained by the kernel and
//! accumulated since the process started (or since the last `wait`-family call
//! for `RUSAGE_CHILDREN`). This binary prints every field for inspection.
//!
//! Key syscall: `getrusage(2)` with `RUSAGE_SELF`.
//!
//! Usage: `print_rusage`
use nix::sys::resource::{UsageWho, getrusage};
use nix::sys::time::TimeValLike as _;

// i64 microsecond counts fit in f64 for practical CPU times (< 2^52 µs ≈ 4500 hours).
#[allow(clippy::cast_precision_loss)]
fn main() {
    let ru = getrusage(UsageWho::RUSAGE_SELF).expect("getrusage");
    let user = ru.user_time().num_microseconds() as f64 / 1e6;
    let sys = ru.system_time().num_microseconds() as f64 / 1e6;

    println!("CPU time (secs):         user={user:.3}; system={sys:.3}");
    println!("Max resident set size:   {}", ru.max_rss());
    println!("Integral shared memory:  {}", ru.shared_integral());
    println!("Integral unshared data:  {}", ru.unshared_data_integral());
    println!("Integral unshared stack: {}", ru.unshared_stack_integral());
    println!("Page reclaims:           {}", ru.minor_page_faults());
    println!("Page faults:             {}", ru.major_page_faults());
    println!("Swaps:                   {}", ru.full_swaps());
    println!(
        "Block I/Os:              input={}; output={}",
        ru.block_reads(),
        ru.block_writes()
    );
    println!("Signals received:        {}", ru.signals());
    println!(
        "IPC messages:            sent={}; received={}",
        ru.ipc_sends(),
        ru.ipc_receives()
    );
    println!(
        "Context switches:        voluntary={}; involuntary={}",
        ru.voluntary_context_switches(),
        ru.involuntary_context_switches()
    );
}
