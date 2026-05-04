//! TLPI §23 — multi-thread CPU burner (`cpu_multithread_burner`).
//!
//! Thread-based alternative to `cpu_multi_burner`.  Each thread burns CPU for
//! the specified duration; all threads run concurrently on available cores.
//!
//! Key differences from the multi-process version:
//! - Threads share an address space; no `fork`/`waitpid` overhead.
//! - Each thread uses a `Deadline = Instant::now() + duration` approach rather
//!   than `SIGALRM` (signals sent to a process go to one arbitrary thread, making
//!   per-thread timer control unreliable with `alarm(2)`).
//! - The shared `stop` flag allows external cancellation of all threads.
//!
//! Observing these N threads with `top -H` will show N CPU-bound threads summing
//! to near N×100% CPU usage on a machine with ≥N cores.
//!
//! Usage: `cpu_multithread_burner [num-threads [seconds]]`
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;

fn burn_thread(stop: &AtomicBool, secs: u64, id: usize) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    let mut counter: u64 = 0;
    loop {
        if stop.load(Ordering::Relaxed) || Instant::now() >= deadline {
            break;
        }
        counter = counter.wrapping_add(1);
    }
    println!("Thread {id}: elapsed≈{secs}s  iterations={counter}");
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let num_threads: usize = args
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4)
        .min(64);
    let secs: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(5).min(5);

    println!("Spawning {num_threads} threads to burn CPU for {secs}s each...");

    let stop = Arc::new(AtomicBool::new(false));

    let handles: Vec<_> = (0..num_threads)
        .map(|id| {
            let stop = Arc::clone(&stop);
            thread::spawn(move || burn_thread(&stop, secs, id))
        })
        .collect();

    for h in handles {
        h.join().map_err(|_| anyhow::anyhow!("thread panicked"))?;
    }

    println!("All threads done.");
    Ok(())
}
