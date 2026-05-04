//! TLPI §33 (supplementary) — Benchmark `Mutex` vs `AtomicU64` vs `RwLock`.
//!
//! The C original benchmarks `pthread_mutex_t` vs `pthread_spinlock_t`.
//! This Rust port compares three synchronisation primitives over `num_threads`
//! threads each incrementing a shared counter `num_loops` times:
//!
//! - `mutex`  — `Mutex<u64>` with `lock() / += 1`
//! - `atomic` — `AtomicU64::fetch_add(1, SeqCst)` (lock-free)
//! - `rwlock` — `RwLock<u64>` with `write() / += 1`
//!
//! Usage: `thread_lock_speed <mode> <num-threads> [num-loops]`
//!        mode: mutex | atomic | rwlock
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

fn bench_mutex(num_threads: usize, num_loops: u64) -> u64 {
    let glob = Arc::new(Mutex::new(0u64));
    let handles: Vec<_> = (0..num_threads)
        .map(|_| {
            let g = Arc::clone(&glob);
            std::thread::spawn(move || {
                for _ in 0..num_loops {
                    *g.lock().unwrap() += 1;
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    *glob.lock().unwrap()
}

fn bench_atomic(num_threads: usize, num_loops: u64) -> u64 {
    let glob = Arc::new(AtomicU64::new(0));
    let handles: Vec<_> = (0..num_threads)
        .map(|_| {
            let g = Arc::clone(&glob);
            std::thread::spawn(move || {
                for _ in 0..num_loops {
                    g.fetch_add(1, Ordering::SeqCst);
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    glob.load(Ordering::SeqCst)
}

fn bench_rwlock(num_threads: usize, num_loops: u64) -> u64 {
    let glob = Arc::new(RwLock::new(0u64));
    let handles: Vec<_> = (0..num_threads)
        .map(|_| {
            let g = Arc::clone(&glob);
            std::thread::spawn(move || {
                for _ in 0..num_loops {
                    *g.write().unwrap() += 1;
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    *glob.read().unwrap()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "mutex".into());
    let num_threads: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(2);
    let num_loops: u64 = args
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);

    println!("Using {mode}; threads={num_threads}; loops={num_loops}");

    let t0 = Instant::now();
    let result = match mode.as_str() {
        "mutex" => bench_mutex(num_threads, num_loops),
        "atomic" => bench_atomic(num_threads, num_loops),
        "rwlock" => bench_rwlock(num_threads, num_loops),
        other => {
            eprintln!("unknown mode '{other}'; use mutex | atomic | rwlock");
            std::process::exit(1);
        }
    };
    let elapsed = t0.elapsed();

    println!("glob = {result}");
    println!("elapsed = {:.3}s", elapsed.as_secs_f64());
}
