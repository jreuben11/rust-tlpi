//! TLPI §19 (supplement) — fanotify filesystem error events (`FAN_FS_ERROR`, Linux 5.16+).
//!
//! `FAN_FS_ERROR` delivers a notification when the kernel detects an internal
//! filesystem error (e.g. a corrupted ext4 journal). Unlike normal fanotify
//! events, error events carry no file descriptor — the kernel cannot open the
//! affected inode safely. The event metadata includes an error code and the
//! ino/dev of the affected object.
//!
//! This demo installs a `FAN_FS_ERROR` mark on the filesystem given as argument
//! and waits for error notifications. In practice filesystem errors are rare;
//! this program is mainly useful for demonstrating the API with a test that
//! triggers synthetic errors.
//!
//! Requires `CAP_SYS_ADMIN`. The optional `-n <loops>` flag exits after N
//! read(2) batches.
//!
//! Usage: `fanotify_errors [-n loops] mount-point`
use anyhow::{Context, Result};
use nix::sys::fanotify::{EventFFlags, Fanotify, InitFlags, MarkFlags, MaskFlags};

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
        .context("Usage: fanotify_errors [-n loops] mount-point")?;

    // FAN_REPORT_FID is required for FAN_FS_ERROR (Linux 5.16+) so the kernel
    // can report inode info for errors that have no associated open fd.
    // nix 0.29 InitFlags does not include FAN_REPORT_FID; use from_bits_retain.
    let init_flags = InitFlags::FAN_CLOEXEC
        | InitFlags::FAN_CLASS_NOTIF
        | InitFlags::from_bits_retain(libc::FAN_REPORT_FID);
    let fan = Fanotify::init(init_flags, EventFFlags::O_RDONLY | EventFFlags::O_LARGEFILE)
        .context("fanotify_init (requires CAP_SYS_ADMIN; FAN_REPORT_FID)")?;

    // FAN_FS_ERROR: filesystem error notifications.
    fan.mark(
        MarkFlags::FAN_MARK_ADD | MarkFlags::FAN_MARK_FILESYSTEM,
        MaskFlags::FAN_FS_ERROR,
        None,
        Some(mount_point.as_str()),
    )
    .context("fanotify_mark FAN_FS_ERROR")?;

    println!("Monitoring {mount_point} for filesystem errors (FAN_FS_ERROR)…");

    let mut loops = 0usize;
    loop {
        if max_loops.is_some_and(|m| loops >= m) {
            break;
        }
        let events = fan.read_events().context("read_events")?;
        for ev in &events {
            println!("fs-error event: mask={:?} pid={}", ev.mask(), ev.pid());
        }
        loops += 1;
    }
    Ok(())
}
