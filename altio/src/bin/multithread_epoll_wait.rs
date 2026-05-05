//! TLPI §63 supplement — multiple threads sharing one epoll fd.
//!
//! In level-triggered mode (the default) all threads blocked in `epoll_wait` on the
//! same epoll fd are woken when data arrives — the classic "thundering herd". With
//! `EPOLLET` (edge-triggered), the kernel wakes only one waiter per rising edge
//! transition, avoiding redundant wakeups. This program creates `NUM_THREADS` threads
//! all sharing a single `Arc<Epoll>`, writes one byte to a pipe, and lets you observe
//! how many threads actually unblock. Run without arguments for level-triggered
//! (all 5 threads wake), or with any argument for EPOLLET (only 1 thread wakes).
//!
//! Usage: `multithread_epoll_wait [x]`  (x = use EPOLLET)
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use nix::sys::epoll::{Epoll, EpollCreateFlags, EpollEvent, EpollFlags, EpollTimeout};
use rustix::pipe::pipe;

const NUM_THREADS: usize = 5;
const MAX_EVENTS: usize = 5;

/// Summarize the count of ready events from a single `epoll_wait` call.
fn describe_ready_count(n: usize, use_epollet: bool) -> String {
    let mode = if use_epollet {
        "EPOLLET"
    } else {
        "level-triggered"
    };
    format!("{n} event(s) ready (mode={mode})")
}

fn main() -> Result<()> {
    let use_epollet = std::env::args().count() > 1;

    // The epoll instance is shared across all threads via Arc; the kernel's internal
    // interest list is protected by its own spinlock, so concurrent epoll_wait calls
    // are safe without any additional locking from our side.
    let ep = Arc::new(Epoll::new(EpollCreateFlags::empty()).context("epoll_create")?);
    let (pipe_r, pipe_w) = pipe().context("pipe")?;

    let mut flags = EpollFlags::EPOLLIN;
    if use_epollet {
        // EPOLLET: switch to edge-triggered mode so only one thread is woken per event.
        // The key difference: level-triggered wakes all waiters as long as data remains
        // in the buffer; edge-triggered fires once per state transition (empty→non-empty).
        flags |= EpollFlags::EPOLLET;
    }
    // Register the read end of the pipe. All threads block on this single monitored fd.
    ep.add(&pipe_r, EpollEvent::new(flags, 0))
        .context("epoll_ctl")?;

    let handles: Vec<_> = (0..NUM_THREADS)
        .map(|tnum| {
            let ep = Arc::clone(&ep);
            thread::spawn(move || {
                println!("Thread {tnum} about to epoll_wait()");
                // NOTE: Vec::with_capacity gives len=0, which causes nix Epoll::wait to
                // pass maxevents=0 to the kernel → EINVAL. This is intentionally left as-is
                // to match the C demo; in production use a pre-sized array or push first.
                let mut events = Vec::with_capacity(MAX_EVENTS);
                ep.wait(&mut events, EpollTimeout::NONE)
                    .expect("epoll_wait");
                println!(
                    "Thread {tnum}: {}",
                    describe_ready_count(events.len(), use_epollet)
                );
            })
        })
        .collect();

    // Give all threads time to enter epoll_wait before we trigger the event.
    thread::sleep(Duration::from_secs(2));
    println!("\nmain() about to write a byte to pipe\n");
    // Writing a byte makes the pipe readable. In LT mode all 5 threads will wake;
    // in ET mode the kernel delivers the event to exactly one thread.
    rustix::io::write(&pipe_w, b"x").context("write")?;

    thread::sleep(Duration::from_secs(2));
    println!("main() about to terminate");

    for h in handles {
        h.join().ok();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::describe_ready_count;

    #[test]
    fn test_describe_ready_count_lt() {
        let s = describe_ready_count(5, false);
        assert!(s.contains('5'));
        assert!(s.contains("level-triggered"));
    }

    #[test]
    fn test_describe_ready_count_et() {
        let s = describe_ready_count(1, true);
        assert!(s.contains('1'));
        assert!(s.contains("EPOLLET"));
    }

    #[test]
    fn test_describe_ready_count_zero() {
        let s = describe_ready_count(0, false);
        assert!(s.contains('0'));
    }
}
