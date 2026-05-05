//! TLPI §52.6 — `mq_notify(3)` with `SA_SIGINFO` handler (`mq_notify_siginfo`).
//!
//! By passing `si_value.sival_int = mqd` in the `sigevent`, the signal handler
//! receives the queue descriptor in `siginfo_t.si_value`, avoiding a global
//! variable.  The `SA_SIGINFO` flag makes `sigaction` deliver the extended
//! `siginfo_t` to the three-argument handler form.
//!
//! Usage: `mq_notify_siginfo /mq-name`
use std::sync::atomic::{AtomicI32, Ordering};

use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_getattr, mq_open, mq_receive};
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::sys::stat::Mode;

// Received mqd from signal's si_value (set by register_notify_siginfo).
static NOTIFIED_MQD: AtomicI32 = AtomicI32::new(-1);

extern "C" fn handler_siginfo(
    _sig: libc::c_int,
    si: *mut libc::siginfo_t,
    _ctx: *mut libc::c_void,
) {
    if !si.is_null() {
        // SAFETY: si is valid when SA_SIGINFO is set.
        // sival_ptr overlaps sival_int; cast the stored pointer back to i32.
        let mqd = unsafe { (*si).si_value().sival_ptr as libc::c_int };
        NOTIFIED_MQD.store(mqd, Ordering::Release);
    }
}

fn register_notify_siginfo(mqd_raw: libc::c_int) -> Result<()> {
    let mut sev: libc::sigevent = unsafe { std::mem::zeroed() };
    sev.sigev_notify = libc::SIGEV_SIGNAL;
    sev.sigev_signo = libc::SIGUSR1;
    // Embed the mqd in si_value so the handler can identify the queue.
    // sival_ptr overlaps sival_int in the C union; store mqd as a pointer-width integer.
    sev.sigev_value = libc::sigval {
        sival_ptr: mqd_raw as usize as *mut libc::c_void,
    };
    // SAFETY: sev is fully initialised for SIGEV_SIGNAL.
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

    use std::os::unix::io::AsRawFd;
    let raw = mqd.as_raw_fd();

    // SA_SIGINFO delivers siginfo_t with si_value.
    // SAFETY: handler_siginfo only stores an atomic — async-signal-safe.
    let sa = SigAction::new(
        SigHandler::SigAction(handler_siginfo),
        SaFlags::SA_RESTART | SaFlags::SA_SIGINFO,
        SigSet::empty(),
    );
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    register_notify_siginfo(raw)?;

    let attr = mq_getattr(&mqd).map_err(|e| anyhow::anyhow!("mq_getattr: {e}"))?;
    let msgsize = usize::try_from(attr.msgsize()).expect("msgsize fits");
    let mut buf = vec![0u8; msgsize];

    loop {
        unsafe { libc::pause() };
        let notified = NOTIFIED_MQD.swap(-1, Ordering::AcqRel);
        if notified != -1 {
            let mut prio = 0u32;
            while let Ok(n) = mq_receive(&mqd, &mut buf, &mut prio) {
                println!(
                    "mqd={notified} priority={prio} msg={:?}",
                    String::from_utf8_lossy(&buf[..n])
                );
            }
            register_notify_siginfo(raw)?;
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

    use super::register_notify_siginfo;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-mqnotifsi", std::process::id())
    }

    #[test]
    fn test_register_notify_siginfo_succeeds() {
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
        register_notify_siginfo(mqd.as_raw_fd()).expect("register");
        unsafe { libc::mq_notify(mqd.as_raw_fd(), std::ptr::null()) };
        mq_unlink(name.as_str()).ok();
    }
}
