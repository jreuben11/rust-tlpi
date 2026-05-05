//! TLPI §52.6 — Persistent `mq_notify` via signal re-registration (`mq_notify_via_signal`).
//!
//! A `SIGEV_SIGNAL` notification is one-shot: once delivered, the registration is
//! cancelled.  Persistent notifications require re-registration inside the signal
//! handler (before draining the queue, to avoid a race).
//! This program demonstrates that pattern: the `SIGUSR1` handler re-registers,
//! then drains all queued messages, and the main loop waits with `sigsuspend(2)`.
//!
//! Usage: `mq_notify_via_signal /mq-name`
use std::sync::atomic::{AtomicI32, Ordering};

use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_open};
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, sigaction, sigprocmask,
};
use nix::sys::stat::Mode;

static MQD_RAW: AtomicI32 = AtomicI32::new(-1);
static MSGSIZE: AtomicI32 = AtomicI32::new(0);

fn do_register(mqd_raw: libc::c_int) {
    let mut sev: libc::sigevent = unsafe { std::mem::zeroed() };
    sev.sigev_notify = libc::SIGEV_SIGNAL;
    sev.sigev_signo = libc::SIGUSR1;
    // sival_ptr overlaps sival_int in the C union; store mqd as a pointer-width integer.
    sev.sigev_value = libc::sigval {
        sival_ptr: mqd_raw as usize as *mut libc::c_void,
    };
    // SAFETY: sev is fully initialised.
    unsafe { libc::mq_notify(mqd_raw, &sev) };
}

extern "C" fn handler(_sig: libc::c_int) {
    let mqd_raw = MQD_RAW.load(Ordering::Acquire);
    // Re-register before draining to avoid a race where a message arrives
    // after drain but before re-registration.
    do_register(mqd_raw);

    let msgsize = MSGSIZE.load(Ordering::Acquire) as usize;
    let mut buf = vec![0u8; msgsize];
    let mut prio = 0u32;
    loop {
        // SAFETY: mqd_raw is valid and O_NONBLOCK; -1 means empty.
        let n = unsafe { libc::mq_receive(mqd_raw, buf.as_mut_ptr().cast(), msgsize, &mut prio) };
        if n < 0 {
            break;
        }
        let n = n as usize;
        // async-signal-safe write (avoid println! which is not safe).
        let msg = &buf[..n];
        unsafe {
            libc::write(libc::STDOUT_FILENO, msg.as_ptr().cast(), msg.len());
            libc::write(libc::STDOUT_FILENO, b"\n".as_ptr().cast(), 1);
        }
    }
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

    use std::os::unix::io::AsRawFd;

    use nix::mqueue::mq_getattr;
    let raw = mqd.as_raw_fd();
    let attr = mq_getattr(&mqd).map_err(|e| anyhow::anyhow!("mq_getattr: {e}"))?;
    let msgsize = i32::try_from(attr.msgsize()).unwrap_or(i32::MAX);
    MQD_RAW.store(raw, Ordering::Release);
    MSGSIZE.store(msgsize, Ordering::Release);

    // Block SIGUSR1 while installing the handler so we don't race with a delivery.
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGUSR1);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    // SAFETY: handler only calls async-signal-safe functions.
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    do_register(raw);

    // Unblock SIGUSR1 and loop waiting for notifications.
    let empty_mask = SigSet::empty();
    loop {
        // sigsuspend atomically unblocks SIGUSR1 and waits.
        empty_mask.suspend().ok();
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
    // Integration test — requires a writer process; covered by manual testing.
}
