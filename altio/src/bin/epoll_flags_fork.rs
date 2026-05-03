//! TLPI §63 supplement — experiment with epoll flags (EPOLLET, EPOLLEXCLUSIVE).
//!
//! Usage: `epoll_flags_fork [-eloprsx] <FIFO> <num-children>`
//!
//! Options (matching the C original):
//! - `-s` create one shared epoll FD before forking (default: each child creates its own)
//! - `-e` include `EPOLLET` (edge-triggered)
//! - `-x` include `EPOLLEXCLUSIVE`
//! - `-o` include `EPOLLONESHOT`
//! - `-p` each child opens the FIFO individually after `fork()`
//! - `-r` each child reads data after `epoll_wait()` returns
//! - `-l` children loop instead of calling `epoll_wait()` just once
use std::os::fd::{AsFd, IntoRawFd};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use nix::sys::epoll::{Epoll, EpollCreateFlags, EpollEvent, EpollFlags, EpollTimeout};
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork};
use rustix::fs::{OFlags, open};

#[allow(clippy::too_many_lines)] // complex multi-flag demo program matching C original
fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 || args[1] == "--help" {
        bail!(
            "Usage: {} [-eloprsx] <FIFO> <num-children>\n  -s shared epoll FD  -e EPOLLET  -x EPOLLEXCLUSIVE  -o EPOLLONESHOT\n  -p open FIFO in child  -r read after wait  -l loop",
            args[0]
        );
    }

    // Parse flags
    let mut events_mask = EpollFlags::EPOLLIN;
    let mut use_one_epoll = false;
    let mut open_in_child = false;
    let mut read_data = false;
    let mut use_loop = false;
    let mut pos = 1usize;

    while pos < args.len() && args[pos].starts_with('-') {
        for c in args[pos].chars().skip(1) {
            match c {
                'e' => events_mask |= EpollFlags::EPOLLET,
                'x' => events_mask |= EpollFlags::EPOLLEXCLUSIVE,
                'o' => events_mask |= EpollFlags::EPOLLONESHOT,
                's' => use_one_epoll = true,
                'p' => open_in_child = true,
                'r' => read_data = true,
                'l' => use_loop = true,
                _ => bail!("Unknown flag: -{c}"),
            }
        }
        pos += 1;
    }

    if pos + 2 > args.len() {
        bail!("Missing FIFO path or num-children");
    }
    let fifo_path = args[pos].clone();
    let num_children: usize = args[pos + 1].parse().context("num-children")?;

    // Open FIFO in parent unless -p
    let parent_fd = if open_in_child {
        None
    } else {
        let fd = open(
            &fifo_path,
            OFlags::RDONLY | OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
        )
        .with_context(|| format!("open {fifo_path}"))?;
        println!("Opened FIFO {fifo_path}");
        Some(fd)
    };

    // Create shared epoll FD if -s
    let shared_ep = if use_one_epoll {
        println!("Creating single epoll FD and adding FIFO");
        let ep = Epoll::new(EpollCreateFlags::empty()).context("epoll_create")?;
        if let Some(ref fd) = parent_fd {
            ep.add(fd.as_fd(), EpollEvent::new(events_mask, 0))
                .context("epoll_ctl add")?;
        }
        Some(ep)
    } else {
        None
    };

    println!();

    // Convert parent_fd to raw for use in children (avoids ownership issues).
    let parent_raw = parent_fd.map(IntoRawFd::into_raw_fd);

    for child_num in 0..num_children {
        // SAFETY: single-threaded before this loop; no mutexes held across fork.
        match unsafe { fork() }.context("fork")? {
            ForkResult::Child => {
                println!("Child {child_num}: created");

                let child_fd_raw = if open_in_child {
                    let fd = open(
                        &fifo_path,
                        OFlags::RDONLY | OFlags::NONBLOCK,
                        rustix::fs::Mode::empty(),
                    )
                    .expect("open FIFO in child");
                    println!("Child {child_num}: opened FIFO {fifo_path}");
                    fd.into_raw_fd()
                } else {
                    parent_raw.unwrap()
                };

                let ep = if shared_ep.is_none() {
                    println!("Child {child_num}: creating epoll FD and adding FIFO");
                    let ep = Epoll::new(EpollCreateFlags::empty()).expect("epoll_create child");
                    // SAFETY: child_fd_raw is valid in child.
                    let bfd = unsafe { std::os::fd::BorrowedFd::borrow_raw(child_fd_raw) };
                    ep.add(bfd, EpollEvent::new(events_mask, 0))
                        .expect("epoll_ctl child");
                    Some(ep)
                } else {
                    None
                };

                let ep_ref = ep.as_ref().or(shared_ep.as_ref()).unwrap();
                let mut events = Vec::new();

                loop {
                    println!("Child {child_num}: about to epoll_wait()");
                    ep_ref
                        .wait(&mut events, EpollTimeout::NONE)
                        .expect("epoll_wait");
                    println!("Child {child_num}: epoll_wait() returned {}", events.len());

                    if read_data {
                        std::thread::sleep(Duration::from_millis(50));
                        let mut buf = vec![0u8; 50_000];
                        // SAFETY: child_fd_raw is valid in child.
                        let bfd = unsafe { std::os::fd::BorrowedFd::borrow_raw(child_fd_raw) };
                        match rustix::io::read(bfd, &mut buf) {
                            Ok(0) => {
                                println!("Child {child_num}: read returned EOF");
                                break;
                            }
                            Ok(n) => println!("Child {child_num}: read returned {n} bytes"),
                            Err(e) => println!("Child {child_num}: read failed: {e}"),
                        }
                    }

                    events.clear();
                    if !use_loop {
                        break;
                    }
                }

                println!("Child {child_num}: terminating");
                // SAFETY: _exit avoids atexit handlers in children.
                unsafe { libc::_exit(libc::EXIT_SUCCESS) };
            }
            ForkResult::Parent { .. } => {}
        }
    }

    std::thread::sleep(Duration::from_millis(50));
    println!("======================");

    for _ in 0..num_children {
        wait().context("wait")?;
    }
    Ok(())
}
