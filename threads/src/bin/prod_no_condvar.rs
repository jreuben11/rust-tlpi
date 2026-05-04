//! TLPI §30.1 (comparison) — Producer/consumer with a busy-wait polling loop.
//!
//! Like `prod_condvar.rs` but the consumer polls the `avail` counter in a
//! tight loop under a mutex instead of waiting on a `Condvar`. This wastes
//! CPU time and is provided as a negative example showing why `Condvar` exists.
//!
//! Usage: `prod_no_condvar <count> [<count> ...]`
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() {
    let counts: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("expected integer count"))
        .collect();

    if counts.is_empty() {
        eprintln!("Usage: prod_no_condvar <count> [<count> ...]");
        std::process::exit(1);
    }

    let tot_required: u64 = counts.iter().sum();
    let avail = Arc::new(Mutex::new(0u64));
    let t0 = Instant::now();

    let handles: Vec<_> = counts
        .into_iter()
        .map(|cnt| {
            let av = Arc::clone(&avail);
            std::thread::spawn(move || {
                for _ in 0..cnt {
                    std::thread::sleep(Duration::from_millis(1));
                    *av.lock().unwrap() += 1;
                }
            })
        })
        .collect();

    let mut num_consumed = 0u64;
    loop {
        // Busy-wait: re-acquire the lock on every iteration even when empty.
        let mut av = avail.lock().unwrap();
        while *av > 0 {
            num_consumed += 1;
            *av -= 1;
            println!(
                "T={:.3}: numConsumed={num_consumed}",
                t0.elapsed().as_secs_f64()
            );
            if num_consumed >= tot_required {
                drop(av);
                for h in handles {
                    h.join().expect("producer panicked");
                }
                return;
            }
        }
    }
}
