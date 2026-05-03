//! TLPI §63 supplement — multiple threads sharing one epoll fd.
//!
//! With `EPOLLET` (edge-triggered) only one thread wakes; without it, all do.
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

fn main() -> Result<()> {
    let use_epollet = std::env::args().count() > 1;

    let ep = Arc::new(Epoll::new(EpollCreateFlags::empty()).context("epoll_create")?);
    let (pipe_r, pipe_w) = pipe().context("pipe")?;

    let mut flags = EpollFlags::EPOLLIN;
    if use_epollet {
        flags |= EpollFlags::EPOLLET;
    }
    ep.add(&pipe_r, EpollEvent::new(flags, 0))
        .context("epoll_ctl")?;

    let handles: Vec<_> = (0..NUM_THREADS)
        .map(|tnum| {
            let ep = Arc::clone(&ep);
            thread::spawn(move || {
                println!("Thread {tnum} about to epoll_wait()");
                let mut events = Vec::with_capacity(MAX_EVENTS);
                ep.wait(&mut events, EpollTimeout::NONE)
                    .expect("epoll_wait");
                println!(
                    "Thread {tnum} completed epoll_wait(); ready = {}",
                    events.len()
                );
            })
        })
        .collect();

    thread::sleep(Duration::from_secs(2));
    println!("\nmain() about to write a byte to pipe\n");
    rustix::io::write(&pipe_w, b"x").context("write")?;

    thread::sleep(Duration::from_secs(2));
    println!("main() about to terminate");

    for h in handles {
        h.join().ok();
    }
    Ok(())
}
