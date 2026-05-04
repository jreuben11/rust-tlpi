//! TLPI §19 (supplement) — Basic fanotify monitoring (`fanotify_init`, `fanotify_mark`).
//!
//! `fanotify` is a more powerful alternative to inotify. Unlike inotify it can
//! monitor entire mount points, report permission events (PERM), and identify
//! the process that caused each event via its pid. `fanotify_init(2)` requires
//! `CAP_SYS_ADMIN`.
//!
//! This demo monitors `FAN_OPEN | FAN_CLOSE | FAN_MODIFY` on the mount point
//! that contains the directory given as argument. For each event it prints the
//! event mask, the pid that triggered it, and the path reconstructed via
//! `/proc/self/fd/<n>`.
//!
//! The optional `-n <loops>` flag exits after N read(2) batches.
//!
//! Usage: `fanotify_basic [-n loops] mount-point`  (requires `CAP_SYS_ADMIN`)
use std::os::fd::AsRawFd;

use anyhow::{Context, Result};
use nix::sys::fanotify::{EventFFlags, Fanotify, InitFlags, MarkFlags, MaskFlags};

fn path_from_fd(fd: std::os::unix::io::RawFd) -> String {
    let link = format!("/proc/self/fd/{fd}");
    std::fs::read_link(&link).map_or_else(|_| link, |p| p.display().to_string())
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();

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

    let mount_point = args
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("Usage: fanotify_basic [-n loops] mount-point"))?;

    // fanotify_init requires CAP_SYS_ADMIN.
    let fan = Fanotify::init(
        InitFlags::FAN_CLOEXEC | InitFlags::FAN_CLASS_NOTIF,
        EventFFlags::O_RDONLY | EventFFlags::O_LARGEFILE,
    )
    .context("fanotify_init (requires CAP_SYS_ADMIN)")?;

    // Mark the mount point for open/close/modify events.
    fan.mark(
        MarkFlags::FAN_MARK_ADD | MarkFlags::FAN_MARK_MOUNT,
        MaskFlags::FAN_OPEN | MaskFlags::FAN_CLOSE | MaskFlags::FAN_MODIFY,
        None,
        Some(mount_point.as_str()),
    )
    .context("fanotify_mark")?;

    println!("Monitoring {mount_point} (fanotify)…");

    let mut loops = 0usize;
    loop {
        if max_loops.is_some_and(|m| loops >= m) {
            break;
        }
        let events = fan.read_events().context("read_events")?;
        for ev in &events {
            let fd = ev.fd();
            let path = fd.map_or_else(|| "<overflow>".to_string(), |f| path_from_fd(f.as_raw_fd()));
            println!("mask={:?} pid={} path={path}", ev.mask(), ev.pid());
        }
        loops += 1;
    }
    Ok(())
}
