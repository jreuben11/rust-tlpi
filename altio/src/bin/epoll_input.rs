//! TLPI §63.5 — epoll event loop monitoring file descriptors for input.
//!
//! `epoll` is the Linux-specific scalable I/O event notification mechanism, designed
//! to replace `select(2)` and `poll(2)` for programs that monitor large numbers of fds.
//! Unlike `poll`, the interest list is maintained in the kernel so `epoll_wait` only
//! returns the ready fds rather than scanning the entire set. This program demonstrates
//! the three fundamental epoll syscalls: `epoll_create1` (create an epoll instance),
//! `epoll_ctl` (add/modify/delete from the interest list), and `epoll_wait` (block
//! until at least one fd is ready). The fd number is stored in the `u64` user-data
//! field of each event so the ready fd can be identified without a reverse lookup.
//!
//! Usage: `epoll_input file...`
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};
use nix::sys::epoll::{Epoll, EpollCreateFlags, EpollEvent, EpollFlags, EpollTimeout};

const MAX_BUF: usize = 1000;
// Maximum events to retrieve per epoll_wait call; controls batch size.
const MAX_EVENTS: usize = 5;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!("Usage: {} file...", args[0]);
    }

    // epoll_create1(0): creates the epoll fd. EPOLL_CLOEXEC can be passed here
    // to set O_CLOEXEC atomically; using EpollCreateFlags::empty() for simplicity.
    let ep = Epoll::new(EpollCreateFlags::empty()).context("epoll_create1")?;

    // Map from raw fd → (File handle, path string) for later reads.
    let mut open_fds: HashMap<i32, (File, String)> = HashMap::new();

    for path in &args[1..] {
        let file = File::open(path).with_context(|| format!("open {path}"))?;
        let fd = file.as_raw_fd();
        println!("Opened \"{path}\" on fd {fd}");
        // epoll_ctl(EPOLL_CTL_ADD): registers the fd in the interest list.
        // We store the fd as the user-data field so epoll_wait can tell us which
        // fd fired without an extra hash lookup.
        ep.add(
            &file,
            EpollEvent::new(EpollFlags::EPOLLIN, u64::from(fd.unsigned_abs())),
        )
        .context("epoll_ctl add")?;
        open_fds.insert(fd, (file, path.clone()));
    }

    let mut num_open = open_fds.len();
    // nix 0.29 Epoll::wait takes &mut [EpollEvent] and uses events.len() as maxevents.
    // Must be a pre-sized array (not an empty Vec) to avoid EINVAL (maxevents=0).
    let mut events = [EpollEvent::empty(); MAX_EVENTS];

    while num_open > 0 {
        println!("About to epoll_wait()");
        // EpollTimeout::NONE blocks indefinitely; the kernel wakes us exactly when
        // at least one fd in the interest list becomes ready.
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
                if flags.contains(EpollFlags::EPOLLIN) {
                    "EPOLLIN "
                } else {
                    ""
                },
                if flags.contains(EpollFlags::EPOLLHUP) {
                    "EPOLLHUP "
                } else {
                    ""
                },
                if flags.contains(EpollFlags::EPOLLERR) {
                    "EPOLLERR "
                } else {
                    ""
                },
            );

            if flags.contains(EpollFlags::EPOLLIN) {
                let mut buf = vec![0u8; MAX_BUF];
                if let Some((file, _)) = open_fds.get_mut(&fd) {
                    let n = file.read(&mut buf).context("read")?;
                    if n == 0 {
                        // Regular files report EOF via read()==0 rather than EPOLLHUP because
                        // EPOLLHUP is only set on socket/pipe close, not file EOF. The fd is
                        // removed from epoll automatically once it is closed (EPOLL_CTL_DEL
                        // not needed because closing the fd removes it from all epoll sets).
                        println!("    closing fd {fd}");
                        open_fds.remove(&fd);
                        num_open -= 1;
                    } else {
                        print!("    read {n} bytes: {}", String::from_utf8_lossy(&buf[..n]));
                    }
                }
            } else if flags.intersects(EpollFlags::EPOLLHUP | EpollFlags::EPOLLERR) {
                // EPOLLHUP: the peer closed its end (pipe/socket); no more data will arrive.
                // EPOLLERR: an error condition, e.g., the write end of a pipe was closed with
                // unread data. Both mean the fd should be removed from monitoring.
                println!("    closing fd {fd}");
                open_fds.remove(&fd);
                num_open -= 1;
            }
        }
    }

    println!("All file descriptors closed; bye");
    Ok(())
}
