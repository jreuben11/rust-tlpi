//! TLPI §63.2 — `poll(2)` on multiple pipe file descriptors.
//!
//! Creates `num-pipes` pipes, writes to `num-writes` randomly selected pipes,
//! then polls the read ends to find which are readable.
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

    // Create all pipes; store (read_fd, write_fd) pairs.
    let pipes: Vec<(OwnedFd, OwnedFd)> = (0..num_pipes)
        .map(|_| pipe().context("pipe"))
        .collect::<Result<_>>()?;

    // Write to randomly selected pipes.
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
        rustix::io::write(write_fd, b"a").context("write")?;
    }

    // Build pollfd array from read ends.
    let mut poll_fds: Vec<PollFd<'_>> = pipes
        .iter()
        .map(|(rfd, _)| PollFd::new(rfd, PollFlags::IN))
        .collect();

    let zero = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let ready = poll(&mut poll_fds, Some(&zero)).context("poll")?;
    println!("poll() returned: {ready}");

    for (i, pfd) in poll_fds.iter().enumerate() {
        if pfd.revents().contains(PollFlags::IN) {
            println!(
                "Readable: {:3}",
                rustix::fd::AsRawFd::as_raw_fd(&pipes[i].0)
            );
        }
    }
    Ok(())
}
