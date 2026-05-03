/// TLPI §23.8 — `timerfd_create(2)`, `timerfd_settime`, `read` events.
///
/// Creates a timerfd, arms it to fire once after 100ms, reads the expiration.
use anyhow::{Context, Result};
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};

fn main() -> Result<()> {
    let fd = timerfd_create(TimerfdClockId::Realtime, TimerfdFlags::CLOEXEC)
        .context("timerfd_create")?;

    let spec = Itimerspec {
        it_interval: Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        }, // one-shot
        it_value: Timespec {
            tv_sec: 0,
            tv_nsec: 100_000_000,
        }, // 100 ms
    };
    timerfd_settime(&fd, TimerfdTimerFlags::empty(), &spec).context("timerfd_settime")?;

    println!("Timer armed for 100ms, waiting...");

    let mut buf = [0u8; 8];
    // Reading a timerfd returns an 8-byte u64 expiration count.
    rustix::io::read(&fd, &mut buf).context("read timerfd")?;
    let count = u64::from_ne_bytes(buf);
    println!("Timer fired {count} time(s)");

    // Re-arm as periodic (every 50ms), read 3 expirations.
    let periodic = Itimerspec {
        it_interval: Timespec {
            tv_sec: 0,
            tv_nsec: 50_000_000,
        }, // 50ms
        it_value: Timespec {
            tv_sec: 0,
            tv_nsec: 50_000_000,
        },
    };
    timerfd_settime(&fd, TimerfdTimerFlags::empty(), &periodic)
        .context("timerfd_settime periodic")?;

    for i in 1..=3 {
        rustix::io::read(&fd, &mut buf).context("read timerfd")?;
        let n = u64::from_ne_bytes(buf);
        println!("Periodic expiration {i}: count={n}");
    }

    Ok(())
}
