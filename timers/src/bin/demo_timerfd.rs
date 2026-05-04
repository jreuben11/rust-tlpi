//! TLPI §23.8 — `timerfd_create(2)`, `timerfd_settime`, `read` events.
//!
//! `timerfd` is a Linux-specific mechanism that delivers timer expirations via
//! a file descriptor, enabling timers to be integrated into `epoll`/`select`/`poll`
//! event loops without signal handlers.
//!
//! How it works:
//! 1. `timerfd_create(clockid, flags)` → returns a new fd.
//! 2. `timerfd_settime(fd, flags, &spec)` → arms the timer; `it_value` is the
//!    initial expiry, `it_interval` is the repeat period (0 = one-shot).
//! 3. `read(fd, buf, 8)` → blocks until expiry, then returns an 8-byte
//!    little-endian `u64` containing the number of expirations since last read.
//!    If the timer expired multiple times before the read, the count accumulates.
//!
//! Key syscalls: `timerfd_create(2)`, `timerfd_settime(2)`, `read(2)`.
use anyhow::{Context, Result};
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};

fn main() -> Result<()> {
    let fd = timerfd_create(TimerfdClockId::Realtime, TimerfdFlags::CLOEXEC)
        .context("timerfd_create")?;

    let spec = Itimerspec {
        // it_interval = 0: one-shot timer (does not repeat after first expiry).
        it_interval: Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        },
        // it_value = 100ms: time until first (and only) expiry.
        it_value: Timespec {
            tv_sec: 0,
            tv_nsec: 100_000_000,
        },
    };
    // TFD_TIMER_ABSTIME not set: it_value is a relative offset from now.
    timerfd_settime(&fd, TimerfdTimerFlags::empty(), &spec).context("timerfd_settime")?;

    println!("Timer armed for 100ms, waiting...");

    let mut buf = [0u8; 8];
    // read(2) on a timerfd blocks until the timer expires, then returns
    // a native-endian u64 containing the number of expirations since last read.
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
