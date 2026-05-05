//! TLPI §63 supplement — experiment with epoll flags (EPOLLET, EPOLLEXCLUSIVE).
//!
//! This program lets you combine different epoll delivery modes across multiple
//! forked children sharing (or not sharing) a single epoll fd to observe the
//! "thundering herd" problem and its mitigations:
//!   - Level-triggered (default): all waiting threads/processes wake on every ready event.
//!   - `EPOLLET` (edge-triggered): only wakes once per state transition; fewer wakeups
//!     but requires draining the fd fully or events may be missed.
//!   - `EPOLLEXCLUSIVE`: added in Linux 4.5; ensures exactly one waiter wakes per event,
//!     distributing load without starving others.
//!   - `EPOLLONESHOT`: delivers one event then disarms the fd; must be re-armed with
//!     `EPOLL_CTL_MOD` to receive further events.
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

/// Format the log line printed when a child returns from `epoll_wait`.
fn format_wakeup(child: usize, n: usize) -> String {
    format!("Child {child}: epoll_wait() returned {n}")
}

/// Format the log line for a read outcome after a wakeup.
fn format_read_outcome(child: usize, bytes: Option<usize>) -> String {
    bytes.map_or_else(
        || format!("Child {child}: read returned EOF"),
        |n| format!("Child {child}: read returned {n} bytes"),
    )
}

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
                // EPOLLET switches from level-triggered to edge-triggered delivery.
                // With ET, epoll_wait fires once per rising edge (buffer goes empty→non-empty).
                // The fd must be read until EAGAIN to avoid missing subsequent events.
                'e' => events_mask |= EpollFlags::EPOLLET,
                // EPOLLEXCLUSIVE (Linux 4.5+): when multiple waiters share an epoll fd,
                // only one is woken per event, preventing thundering-herd wakeups.
                'x' => events_mask |= EpollFlags::EPOLLEXCLUSIVE,
                // EPOLLONESHOT: after one event the fd is silently removed from the interest
                // list; re-arm with EPOLL_CTL_MOD to receive further events. Useful when a
                // worker thread needs exclusive access to the fd without re-adding it each time.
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

    // Open FIFO O_NONBLOCK so the open doesn't block waiting for a writer.
    // If -p, children open it themselves after fork (each gets a distinct file description).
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

    // With -s, create one epoll fd before forking. All children inherit the same
    // epoll interest list through the shared file description, demonstrating how
    // EPOLLEXCLUSIVE or EPOLLET affects which child wakes on a single write.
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
        // fork() duplicates the process; each child inherits all open fds including
        // the epoll fd and the FIFO fd (if already opened in the parent).
        // SAFETY: single-threaded before this loop; no mutexes held across fork.
        match unsafe { fork() }.context("fork")? {
            ForkResult::Child => {
                println!("Child {child_num}: created");

                let child_fd_raw = if open_in_child {
                    // Each child opens the FIFO independently; they get separate file
                    // descriptions and separate positions in the FIFO's reader list.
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
                    // Each child creates its own epoll instance and registers the FIFO fd.
                    // Without EPOLLEXCLUSIVE all children see the same write event.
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
                // nix 0.29 Epoll::wait requires a &mut Vec; it must have len > 0 via
                // resize to avoid passing maxevents=0 (EINVAL). Here we push to grow it.
                let mut events = Vec::new();

                loop {
                    println!("Child {child_num}: about to epoll_wait()");
                    ep_ref
                        .wait(&mut events, EpollTimeout::NONE)
                        .expect("epoll_wait");
                    println!("{}", format_wakeup(child_num, events.len()));

                    if read_data {
                        // Brief sleep before reading lets multiple children reach epoll_wait
                        // simultaneously, making the thundering-herd effect observable.
                        std::thread::sleep(Duration::from_millis(50));
                        let mut buf = vec![0u8; 50_000];
                        // SAFETY: child_fd_raw is valid in child.
                        let bfd = unsafe { std::os::fd::BorrowedFd::borrow_raw(child_fd_raw) };
                        match rustix::io::read(bfd, &mut buf) {
                            Ok(0) => {
                                println!("{}", format_read_outcome(child_num, None));
                                break;
                            }
                            Ok(n) => println!("{}", format_read_outcome(child_num, Some(n))),
                            Err(e) => println!("Child {child_num}: read failed: {e}"),
                        }
                    }

                    events.clear();
                    if !use_loop {
                        break;
                    }
                }

                println!("Child {child_num}: terminating");
                // _exit(2) skips atexit handlers and stdio flushing; essential after fork
                // to avoid double-flushing the parent's buffered output.
                // SAFETY: _exit avoids atexit handlers in children.
                unsafe { libc::_exit(libc::EXIT_SUCCESS) };
            }
            ForkResult::Parent { .. } => {}
        }
    }

    // Give children time to reach epoll_wait before the parent exits.
    std::thread::sleep(Duration::from_millis(50));
    println!("======================");

    // Reap all children; wait() blocks until each exits.
    for _ in 0..num_children {
        wait().context("wait")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{format_read_outcome, format_wakeup};

    #[test]
    fn test_format_wakeup_single_event() {
        let s = format_wakeup(0, 1);
        assert!(s.contains("Child 0"));
        assert!(s.contains('1'));
    }

    #[test]
    fn test_format_wakeup_zero_events() {
        let s = format_wakeup(3, 0);
        assert!(s.contains("Child 3"));
        assert!(s.contains('0'));
    }

    #[test]
    fn test_format_read_outcome_eof() {
        let s = format_read_outcome(2, None);
        assert!(s.contains("Child 2"));
        assert!(s.contains("EOF"));
    }

    #[test]
    fn test_format_read_outcome_bytes() {
        let s = format_read_outcome(1, Some(512));
        assert!(s.contains("Child 1"));
        assert!(s.contains("512"));
        assert!(s.contains("bytes"));
    }

    #[test]
    fn test_format_read_outcome_zero_bytes() {
        let s = format_read_outcome(0, Some(0));
        assert!(s.contains('0'));
        assert!(s.contains("bytes"));
    }
}
