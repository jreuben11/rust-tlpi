//! TLPI §63.2 — `poll(2)` on multiple pipe file descriptors.
//!
//! `poll(2)` improves on `select(2)` by accepting a flat array of `pollfd` structs
//! instead of three bitmask `fd_sets`, removing the `FD_SETSIZE` (1024) limit and the
//! O(nfds) scan of the entire set. Each `pollfd` carries both the desired events
//! (`events`) and a kernel-written result (`revents`), so the caller can separate
//! "what I want" from "what happened". This program creates N pipes, writes to a
//! random subset of them, then calls `poll` with a zero timeout (non-blocking check)
//! to see which read ends are immediately readable — demonstrating `POLLIN` detection.
//!
//! Usage: `poll_pipes num-pipes [num-writes]`
use anyhow::{Context, Result, bail};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::fd::OwnedFd;
use rustix::pipe::pipe;
use rustix::time::Timespec;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!("Usage: {} num-pipes [num-writes]", args[0]);
    }

    let num_pipes: usize = args[1].parse().context("num-pipes")?;
    let num_writes: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);

    // Each pipe(2) returns a kernel buffer with two file descriptors.
    // Data written to .1 (write end) can be read from .0 (read end).
    let pipes: Vec<(OwnedFd, OwnedFd)> = (0..num_pipes)
        .map(|_| pipe().context("pipe"))
        .collect::<Result<_>>()?;

    // Use a simple LCG to pick which pipes to write to without pulling in rand.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as usize;

    for i in 0..num_writes {
        let idx = (seed.wrapping_add(i * 6_364_136_223_846_793_005)) % num_pipes;
        let write_fd = &pipes[idx].1;
        println!(
            "Writing to fd: {:3} (read fd: {:3})",
            rustix::fd::AsRawFd::as_raw_fd(write_fd),
            rustix::fd::AsRawFd::as_raw_fd(&pipes[idx].0),
        );
        // A single-byte write makes the read end readable; POSIX guarantees atomic
        // writes up to PIPE_BUF (4096 bytes on Linux) without interleaving.
        rustix::io::write(write_fd, b"a").context("write")?;
    }

    // Build the pollfd array monitoring the read end of every pipe for POLLIN.
    // PollFd holds a borrow of the OwnedFd, so the fd stays valid for the call.
    let mut poll_fds: Vec<PollFd<'_>> = pipes
        .iter()
        .map(|(rfd, _)| PollFd::new(rfd, PollFlags::IN))
        .collect();

    // Zero timeout: poll returns immediately reporting only currently-ready fds.
    // A negative timeout would block indefinitely; a positive timeout would wait up
    // to that many milliseconds.
    let zero = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let ready = poll(&mut poll_fds, Some(&zero)).context("poll")?;
    println!("poll() returned: {ready}");

    for (i, pfd) in poll_fds.iter().enumerate() {
        // revents is written by the kernel; check POLLIN to find which pipes have data.
        if pfd.revents().contains(PollFlags::IN) {
            println!(
                "Readable: {:3}",
                rustix::fd::AsRawFd::as_raw_fd(&pipes[i].0)
            );
        }
    }
    Ok(())
}
