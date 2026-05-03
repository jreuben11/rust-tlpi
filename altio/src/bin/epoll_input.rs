//! TLPI §63.5 — epoll event loop monitoring file descriptors for input.
//!
//! Opens each file on the command line, adds it to an epoll interest list,
//! and loops calling `epoll_wait` until all files have been closed (HUP/ERR).
//!
//! Usage: `epoll_input file...`
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};
use nix::sys::epoll::{Epoll, EpollCreateFlags, EpollEvent, EpollFlags, EpollTimeout};

const MAX_BUF: usize = 1000;
const MAX_EVENTS: usize = 5;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!("Usage: {} file...", args[0]);
    }

    let ep = Epoll::new(EpollCreateFlags::empty()).context("epoll_create1")?;

    // Map from raw fd → (File handle, path string) for later reads.
    let mut open_fds: HashMap<i32, (File, String)> = HashMap::new();

    for path in &args[1..] {
        let file = File::open(path).with_context(|| format!("open {path}"))?;
        let fd = file.as_raw_fd();
        println!("Opened \"{path}\" on fd {fd}");
        ep.add(
            &file,
            EpollEvent::new(EpollFlags::EPOLLIN, u64::from(fd.unsigned_abs())),
        )
        .context("epoll_ctl add")?;
        open_fds.insert(fd, (file, path.clone()));
    }

    let mut num_open = open_fds.len();
    // nix 0.29 Epoll::wait takes &mut [EpollEvent] and uses events.len() as maxevents.
    let mut events = [EpollEvent::empty(); MAX_EVENTS];

    while num_open > 0 {
        println!("About to epoll_wait()");
        let n = ep
            .wait(&mut events, EpollTimeout::NONE)
            .context("epoll_wait")?;
        println!("Ready: {n}");

        for ev in &events[..n] {
            #[allow(clippy::cast_possible_truncation)] // fd values always fit in i32
            let fd = ev.data() as i32;
            let flags = ev.events();
            println!(
                "  fd={fd}; events: {}{}{}",
                if flags.contains(EpollFlags::EPOLLIN) { "EPOLLIN " } else { "" },
                if flags.contains(EpollFlags::EPOLLHUP) { "EPOLLHUP " } else { "" },
                if flags.contains(EpollFlags::EPOLLERR) { "EPOLLERR " } else { "" },
            );

            if flags.contains(EpollFlags::EPOLLIN) {
                let mut buf = vec![0u8; MAX_BUF];
                if let Some((file, _)) = open_fds.get_mut(&fd) {
                    let n = file.read(&mut buf).context("read")?;
                    if n == 0 {
                        // EOF — regular files don't send EPOLLHUP, so treat read(0) as close.
                        println!("    closing fd {fd}");
                        open_fds.remove(&fd);
                        num_open -= 1;
                    } else {
                        print!("    read {n} bytes: {}", String::from_utf8_lossy(&buf[..n]));
                    }
                }
            } else if flags.intersects(EpollFlags::EPOLLHUP | EpollFlags::EPOLLERR) {
                println!("    closing fd {fd}");
                open_fds.remove(&fd);
                num_open -= 1;
            }
        }
    }

    println!("All file descriptors closed; bye");
    Ok(())
}
