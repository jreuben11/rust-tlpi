//! TLPI §30.4 — Join multiple threads as they terminate.
//!
//! Creates one thread per command-line argument. Each thread sleeps for the
//! number of milliseconds given, then terminates. A shared `Condvar` lets
//! the main thread wake up as soon as any thread finishes so it can join
//! and reap it immediately rather than polling.
//!
//! This models `thread_multijoin.c`, which uses `pthread_cond_signal` to
//! notify the main thread when a worker sets its state to `TERMINATED`.
//!
//! Usage: `thread_multijoin <ms> [<ms> ...]`
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Alive,
    Terminated,
    Joined,
}

struct Shared {
    states: Mutex<Vec<State>>,
    cond: Condvar,
}

fn main() {
    let sleep_ms: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("expected integer milliseconds"))
        .collect();

    if sleep_ms.is_empty() {
        eprintln!("Usage: thread_multijoin <ms> [<ms> ...]");
        std::process::exit(1);
    }

    let n = sleep_ms.len();
    let shared = Arc::new(Shared {
        states: Mutex::new(vec![State::Alive; n]),
        cond: Condvar::new(),
    });

    let handles: Vec<_> = sleep_ms
        .into_iter()
        .enumerate()
        .map(|(idx, ms)| {
            let sh = Arc::clone(&shared);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                println!("Thread {idx} terminating");
                {
                    let mut states = sh.states.lock().unwrap();
                    states[idx] = State::Terminated;
                    // Drop the guard before notify_one to avoid waking the
                    // consumer while the lock is still held.
                    drop(states);
                }
                sh.cond.notify_one();
            })
        })
        .collect();

    let mut num_live = n;
    while num_live > 0 {
        // Collect all newly-terminated threads under the lock, then drop it.
        let terminated: Vec<usize> = {
            let mut states = shared
                .cond
                .wait_while(shared.states.lock().unwrap(), |s| {
                    s.iter().all(|&st| st != State::Terminated)
                })
                .unwrap();
            let t: Vec<usize> = (0..n).filter(|&i| states[i] == State::Terminated).collect();
            for &i in &t {
                states[i] = State::Joined;
            }
            t
            // states (MutexGuard) is dropped here.
        };

        for idx in terminated {
            num_live -= 1;
            println!("Reaped thread {idx} (num_live={num_live})");
        }
    }

    for h in handles {
        let _ = h.join();
    }
}
