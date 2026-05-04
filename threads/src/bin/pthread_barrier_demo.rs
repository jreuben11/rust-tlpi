//! TLPI §30.7 (barrier supplement) — `Barrier` synchronisation point.
//!
//! A `pthread_barrier_t` blocks a fixed number of threads until all have
//! arrived, then unblocks all of them simultaneously. `std::sync::Barrier`
//! provides the same semantics.
//!
//! Each thread loops `num_barriers` times: sleep a short duration, then
//! call `barrier.wait()`. When all `num_threads` threads have called
//! `wait`, they all unblock together. The thread whose `wait` returns
//! `BarrierWaitResult::is_leader()` prints the barrier-passed message.
//!
//! Usage: `pthread_barrier_demo <num-barriers> <num-threads>`
use std::sync::{Arc, Barrier};
use std::time::Duration;

fn main() {
    let mut args = std::env::args().skip(1);
    let num_barriers: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(2);
    let num_threads: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(3);

    let barrier = Arc::new(Barrier::new(num_threads));

    let handles: Vec<_> = (0..num_threads)
        .map(|tid| {
            let b = Arc::clone(&barrier);
            std::thread::spawn(move || {
                println!("Thread {tid} started");
                for j in 0..num_barriers {
                    std::thread::sleep(Duration::from_millis(10));
                    println!("Thread {tid} about to wait on barrier {j}");
                    let res = b.wait();
                    if res.is_leader() {
                        println!("Thread {tid} passed barrier {j}: BARRIER_SERIAL_THREAD\n");
                    } else {
                        println!("Thread {tid} passed barrier {j}: return value was 0");
                    }
                }
                println!("Thread {tid} terminating");
            })
        })
        .collect();

    for h in handles {
        h.join().expect("thread panicked");
    }
}
