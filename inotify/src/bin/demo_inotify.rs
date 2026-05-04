//! TLPI §19.1 — inotify event monitoring (`inotify_init1`, `inotify_add_watch`).
//!
//! Watches each pathname given on the command line for all filesystem events.
//! For each event received, prints the watch descriptor, cookie (for rename
//! pairs), event mask flags, and optional filename.
//!
//! The inotify fd is created with `IN_NONBLOCK`; `poll(2)` blocks until at
//! least one event is ready, then `inotify::Reader` drains all buffered events
//! in a non-blocking pass. This avoids the re-entrant blocking that occurs
//! when a blocking fd's internal buffer is exhausted mid-iteration.
//!
//! The optional `-n <loops>` argument limits the number of poll→drain cycles
//! before exiting, enabling integration tests.
//!
//! Usage: `demo_inotify [-n loops] pathname...`
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};
use rustix::fs::inotify::{self, WatchFlags};

fn display_flags(flags: inotify::ReadFlags) {
    use inotify::ReadFlags as F;
    let pairs: &[(F, &str)] = &[
        (F::ACCESS, "IN_ACCESS"),
        (F::ATTRIB, "IN_ATTRIB"),
        (F::CLOSE_NOWRITE, "IN_CLOSE_NOWRITE"),
        (F::CLOSE_WRITE, "IN_CLOSE_WRITE"),
        (F::CREATE, "IN_CREATE"),
        (F::DELETE, "IN_DELETE"),
        (F::DELETE_SELF, "IN_DELETE_SELF"),
        (F::IGNORED, "IN_IGNORED"),
        (F::ISDIR, "IN_ISDIR"),
        (F::MODIFY, "IN_MODIFY"),
        (F::MOVE_SELF, "IN_MOVE_SELF"),
        (F::MOVED_FROM, "IN_MOVED_FROM"),
        (F::MOVED_TO, "IN_MOVED_TO"),
        (F::OPEN, "IN_OPEN"),
        (F::QUEUE_OVERFLOW, "IN_Q_OVERFLOW"),
        (F::UNMOUNT, "IN_UNMOUNT"),
    ];
    let names: Vec<&str> = pairs
        .iter()
        .filter_map(|&(f, n)| flags.contains(f).then_some(n))
        .collect();
    print!("mask = {}", names.join(" "));
}

fn print_event(event: &inotify::Event<'_>) {
    print!("    wd ={:2}; ", event.wd());
    if event.cookie() > 0 {
        print!("cookie ={:4}; ", event.cookie());
    }
    display_flags(event.events());
    println!();
    if let Some(name) = event.file_name() {
        println!("        name = {}", name.to_string_lossy());
    }
}

/// Block until the fd is readable via poll(2).
fn poll_readable(fd: std::os::unix::io::RawFd) {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    unsafe { libc::poll(std::ptr::addr_of_mut!(pfd), 1, -1) };
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();

    // Optional -n <loops> flag: stop after this many poll→drain cycles.
    let max_loops: Option<usize> = if args.first().is_some_and(|a| a == "-n") {
        let n = args
            .get(1)
            .and_then(|s| s.parse().ok())
            .context("-n requires an integer")?;
        args.drain(..2);
        Some(n)
    } else {
        None
    };

    if args.is_empty() {
        bail!("Usage: demo_inotify [-n loops] pathname...");
    }

    // NONBLOCK so Reader::next() returns EAGAIN when the buffer is exhausted,
    // preventing a second blocking read after the first batch is consumed.
    let inot = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)?;
    let raw_fd = inot.as_raw_fd();

    for path in &args {
        let wd = inotify::add_watch(&inot, path, WatchFlags::ALL_EVENTS)
            .with_context(|| format!("inotify_add_watch({path})"))?;
        println!("Watching {path} using wd {wd}");
    }

    let mut buf = [MaybeUninit::uninit(); 4096];
    let mut loops = 0usize;

    loop {
        if max_loops.is_some_and(|max| loops >= max) {
            break;
        }
        // Block until at least one event is ready.
        poll_readable(raw_fd);
        // Drain all buffered events non-blockingly.
        let mut reader = inotify::Reader::new(&inot, &mut buf);
        loop {
            match reader.next() {
                Err(rustix::io::Errno::AGAIN) => break,
                Err(e) => return Err(e.into()),
                Ok(event) => print_event(&event),
            }
        }
        loops += 1;
    }
    Ok(())
}
