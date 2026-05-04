//! TLPI §30.2 — Producer/consumer synchronization with `Condvar`.
//!
//! Each command-line argument is the number of units one producer thread will
//! generate. Producers sleep for 1 ms per unit, then increment the `avail`
//! counter under a `Mutex` and signal a `Condvar`. The main (consumer) thread
//! waits on the `Condvar`, drains available units, and exits when all
//! `totRequired` units have been consumed.
//!
//! The `Condvar` avoids the busy-wait seen in `prod_no_condvar.rs`.
//!
//! Usage: `prod_condvar <count> [<count> ...]`
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

fn main() {
    let counts: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("expected integer count"))
        .collect();

    if counts.is_empty() {
        eprintln!("Usage: prod_condvar <count> [<count> ...]");
        std::process::exit(1);
    }

    let tot_required: u64 = counts.iter().sum();
    let state = Arc::new((Mutex::new(0u64), Condvar::new()));
    let t0 = Instant::now();

    let handles: Vec<_> = counts
        .into_iter()
        .map(|cnt| {
            let st = Arc::clone(&state);
            std::thread::spawn(move || {
                for _ in 0..cnt {
                    std::thread::sleep(Duration::from_millis(1));
                    let (lock, cond) = st.as_ref();
                    *lock.lock().unwrap() += 1;
                    cond.notify_one();
                }
            })
        })
        .collect();

    let mut num_consumed = 0u64;
    loop {
        let (lock, cond) = state.as_ref();
        // Hold the MutexGuard only for the drain; drop it before the join.
        let batch: u64 = {
            let mut avail = cond.wait_while(lock.lock().unwrap(), |a| *a == 0).unwrap();
            let n = *avail;
            *avail = 0;
            n
            // avail (MutexGuard) is dropped here.
        };
        for i in 1..=batch {
            num_consumed += 1;
            println!(
                "T={:.3}: numConsumed={num_consumed}",
                t0.elapsed().as_secs_f64()
            );
            let _ = i;
        }
        if num_consumed >= tot_required {
            for h in handles {
                h.join().expect("producer panicked");
            }
            return;
        }
    }
}
