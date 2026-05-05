//! TLPI §52.6 — `mq_notify(3)` with `SIGEV_SIGNAL` (`mq_notify_sig`).
//!
//! `mq_notify(3)` arranges for a notification event when a message arrives on
//! an empty queue.  Only one process may be registered at a time; registration
//! is one-shot (cleared after delivery).  Here `SIGEV_SIGNAL` sends `SIGUSR1`
//! to the calling process.  The handler reads and prints all messages, then
//! the process re-registers for the next notification.
//!
//! Usage: `mq_notify_sig /mq-name`
use std::sync::atomic::{AtomicI32, Ordering};

use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_getattr, mq_open, mq_receive};
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::sys::stat::Mode;

// The raw queue descriptor (mqd_t = int on Linux) shared with the signal handler.
static MQD_RAW: AtomicI32 = AtomicI32::new(-1);
// Flag set by handler to wake the main loop.
static GOT_NOTIFY: AtomicI32 = AtomicI32::new(0);

extern "C" fn handler(_sig: libc::c_int) {
    // Mark that a notification arrived; main loop will drain the queue.
    GOT_NOTIFY.store(1, Ordering::Release);
}

fn register_notify(mqd_raw: libc::c_int) -> Result<()> {
    let mut sev: libc::sigevent = unsafe { std::mem::zeroed() };
    sev.sigev_notify = libc::SIGEV_SIGNAL;
    sev.sigev_signo = libc::SIGUSR1;
    // SAFETY: mq_notify registers the sigevent; sev is valid for the duration.
    let rc = unsafe { libc::mq_notify(mqd_raw, &sev) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "mq_notify: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /mq-name", args[0]);
    }
    let name = args.get(1).context("name")?;

    let mqd = mq_open(
        name.as_str(),
        MQ_OFlag::O_RDONLY | MQ_OFlag::O_NONBLOCK,
        Mode::empty(),
        None,
    )
    .map_err(|e| anyhow::anyhow!("mq_open: {e}"))?;

    // Store raw fd for use in the handler.
    use std::os::unix::io::AsRawFd;
    let raw = mqd.as_raw_fd();
    MQD_RAW.store(raw, Ordering::Release);

    // Install SIGUSR1 handler (non-SA_SIGINFO).
    // SAFETY: handler is async-signal-safe (only stores an atomic).
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    register_notify(raw)?;

    let attr = mq_getattr(&mqd).map_err(|e| anyhow::anyhow!("mq_getattr: {e}"))?;
    let msgsize = usize::try_from(attr.msgsize()).expect("msgsize fits");
    let mut buf = vec![0u8; msgsize];

    loop {
        // Pause until signal arrives.
        unsafe { libc::pause() };
        if GOT_NOTIFY.swap(0, Ordering::AcqRel) != 0 {
            // Drain all available messages.
            let mut prio = 0u32;
            while let Ok(n) = mq_receive(&mqd, &mut buf, &mut prio) {
                println!(
                    "priority={prio} msg={:?}",
                    String::from_utf8_lossy(&buf[..n])
                );
            }
            // Re-register for the next notification.
            register_notify(raw)?;
        }
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use nix::mqueue::{MQ_OFlag, MqAttr, mq_open, mq_unlink};
    use nix::sys::stat::Mode;

    use super::register_notify;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-mqnotifsig", std::process::id())
    }

    #[test]
    fn test_register_notify_succeeds() {
        let name = unique_name();
        let attr = MqAttr::new(0, 4, 32, 0);
        let mqd = mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDONLY,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("create");
        use std::os::unix::io::AsRawFd;
        register_notify(mqd.as_raw_fd()).expect("register_notify");
        // Cancel the registration before cleanup.
        unsafe { libc::mq_notify(mqd.as_raw_fd(), std::ptr::null()) };
        mq_unlink(name.as_str()).ok();
    }
}
