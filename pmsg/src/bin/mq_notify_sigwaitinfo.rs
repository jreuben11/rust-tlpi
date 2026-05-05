//! TLPI §52.6 — `mq_notify` + `sigwaitinfo(2)` (`mq_notify_sigwaitinfo`).
//!
//! Instead of a signal handler, this program blocks `SIGUSR1` and calls
//! `sigwaitinfo(2)` to synchronously receive the notification.  The
//! `siginfo_t.si_value` field carries the queue descriptor (set via `sigevent`),
//! enabling identification of the queue without globals.
//!
//! Usage: `mq_notify_sigwaitinfo /mq-name`
use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_getattr, mq_open, mq_receive};
use nix::sys::signal::{SigSet, SigmaskHow, Signal, sigprocmask};
use nix::sys::stat::Mode;

fn register_notify(mqd_raw: libc::c_int) -> Result<()> {
    let mut sev: libc::sigevent = unsafe { std::mem::zeroed() };
    sev.sigev_notify = libc::SIGEV_SIGNAL;
    sev.sigev_signo = libc::SIGUSR1;
    // sival_ptr overlaps sival_int in the C union; store mqd as a pointer-width integer.
    sev.sigev_value = libc::sigval {
        sival_ptr: mqd_raw as usize as *mut libc::c_void,
    };
    // SAFETY: mq_notify registers the sigevent for one-shot delivery.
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

    // Block SIGUSR1 so it is pending until sigwaitinfo() consumes it.
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGUSR1);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    register_notify(raw)?;

    let attr = mq_getattr(&mqd).map_err(|e| anyhow::anyhow!("mq_getattr: {e}"))?;
    let msgsize = usize::try_from(attr.msgsize()).expect("msgsize fits");
    let mut buf = vec![0u8; msgsize];

    loop {
        let mut si: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: sigwaitinfo atomically waits for the masked signal and fills si.
        let rc = unsafe { libc::sigwaitinfo(mask.as_ref(), &mut si) };
        if rc == -1 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            return Err(anyhow::anyhow!("sigwaitinfo: {err}"));
        }
        // sival_ptr overlaps sival_int; cast stored pointer-width value back to i32.
        let notified_mqd = unsafe { si.si_value().sival_ptr as libc::c_int };
        let mut prio = 0u32;
        while let Ok(n) = mq_receive(&mqd, &mut buf, &mut prio) {
            println!(
                "mqd={notified_mqd} priority={prio} msg={:?}",
                String::from_utf8_lossy(&buf[..n])
            );
        }
        register_notify(raw)?;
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
        format!("/tlpi-test-{}-mqnotsigw", std::process::id())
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
        register_notify(mqd.as_raw_fd()).expect("register");
        unsafe { libc::mq_notify(mqd.as_raw_fd(), std::ptr::null()) };
        mq_unlink(name.as_str()).ok();
    }
}
