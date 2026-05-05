//! TLPI §19 (supplement) — fanotify rename events (`FAN_RENAME`, Linux 5.17+).
//!
//! `FAN_RENAME` delivers a single event carrying both the source and
//! destination of a rename, rather than the separate `FAN_MOVED_FROM` /
//! `FAN_MOVED_TO` pair used in inotify. The event is only generated when both
//! the source and target directories are watched. `FAN_REPORT_TARGET_FID`
//! includes the target directory's FID in the event metadata.
//!
//! Requires `CAP_SYS_ADMIN`. The optional `-n <loops>` flag exits after N
//! read(2) batches.
//!
//! Usage: `fanotify_rename [-n loops] mount-point`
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
        .context("Usage: fanotify_rename [-n loops] mount-point")?;

    // FAN_RENAME requires FAN_REPORT_FID | FAN_REPORT_DIR_FID | FAN_REPORT_NAME (Linux 5.17+);
    // the kernel returns EINVAL if FAN_REPORT_NAME is absent. nix 0.29 InitFlags omits these
    // constants — use from_bits_retain.
    let init_flags = InitFlags::FAN_CLOEXEC
        | InitFlags::FAN_CLASS_NOTIF
        | InitFlags::from_bits_retain(
            libc::FAN_REPORT_FID | libc::FAN_REPORT_DIR_FID | libc::FAN_REPORT_NAME,
        );
    let fan = Fanotify::init(init_flags, EventFFlags::O_RDONLY | EventFFlags::O_LARGEFILE)
        .context("fanotify_init (requires CAP_SYS_ADMIN; FAN_REPORT_FID)")?;

    // FAN_RENAME requires FAN_MARK_FILESYSTEM (not FAN_MARK_MOUNT) — the kernel added this
    // restriction after 5.17; FAN_MARK_MOUNT with FAN_RENAME returns EINVAL on 6.x.
    // FAN_RENAME is also mutually exclusive with FAN_MOVED_FROM/FAN_MOVED_TO.
    fan.mark(
        MarkFlags::FAN_MARK_ADD | MarkFlags::FAN_MARK_FILESYSTEM,
        MaskFlags::FAN_RENAME,
        None,
        Some(mount_point.as_str()),
    )
    .context("fanotify_mark FAN_RENAME")?;

    println!("Monitoring {mount_point} for rename events (FAN_RENAME)…");

    let mut loops = 0usize;
    loop {
        if max_loops.is_some_and(|m| loops >= m) {
            break;
        }
        let events = fan.read_events().context("read_events")?;
        for ev in &events {
            let mask = ev.mask();
            println!("rename event: mask={mask:?} pid={}", ev.pid());
        }
        loops += 1;
    }
    Ok(())
}
