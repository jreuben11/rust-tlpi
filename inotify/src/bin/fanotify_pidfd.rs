//! TLPI §19 (supplement) — fanotify with `FAN_REPORT_PIDFD` (Linux 5.15+).
//!
//! `FAN_REPORT_PIDFD` makes the kernel include a pidfd for the process that
//! triggered each event instead of a plain pid. A pidfd is a stable reference
//! to a process — unlike a pid it cannot be recycled — allowing reliable
//! signal delivery or credential inspection even under rapid process churn.
//!
//! Requires `CAP_SYS_ADMIN`. The optional `-n <loops>` flag exits after N
//! read(2) batches.
//!
//! Usage: `fanotify_pidfd [-n loops] mount-point`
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
        .ok_or_else(|| anyhow::anyhow!("Usage: fanotify_pidfd [-n loops] mount-point"))?;

    // FAN_REPORT_PIDFD embeds pidfd in each event (Linux 5.15+).
    let fan = Fanotify::init(
        InitFlags::FAN_CLOEXEC | InitFlags::FAN_CLASS_NOTIF | InitFlags::FAN_REPORT_PIDFD,
        EventFFlags::O_RDONLY | EventFFlags::O_LARGEFILE,
    )
    .context("fanotify_init with FAN_REPORT_PIDFD (requires Linux 5.15 + CAP_SYS_ADMIN)")?;

    fan.mark(
        MarkFlags::FAN_MARK_ADD | MarkFlags::FAN_MARK_MOUNT,
        MaskFlags::FAN_OPEN | MaskFlags::FAN_CLOSE,
        None,
        Some(mount_point.as_str()),
    )
    .context("fanotify_mark")?;

    println!("Monitoring {mount_point} with FAN_REPORT_PIDFD…");

    let mut loops = 0usize;
    loop {
        if max_loops.is_some_and(|m| loops >= m) {
            break;
        }
        let events = fan.read_events().context("read_events")?;
        for ev in &events {
            // With FAN_REPORT_PIDFD the pid field holds a pidfd.
            println!("mask={:?} pid/pidfd={}", ev.mask(), ev.pid());
        }
        loops += 1;
    }
    Ok(())
}
