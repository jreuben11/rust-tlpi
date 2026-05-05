//! TLPI §52.6 — `mq_notify(3)` with `SIGEV_THREAD` (`mq_notify_thread`).
//!
//! `SIGEV_THREAD` spawns a new thread and invokes the callback function when a
//! message arrives.  The callback drains the queue and re-registers.  libc's
//! `sigevent` does not expose the `sigev_notify_function` slot directly; a local
//! `#[repr(C)]` struct matching the kernel/glibc layout on x86_64 Linux is used.
//!
//! Usage: `mq_notify_thread /mq-name`
use std::sync::atomic::{AtomicI32, Ordering};

use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_open};
use nix::sys::stat::Mode;

/// glibc/kernel `sigevent` layout on x86_64 Linux — exposes `_sigev_thread`.
/// libc only exports `sigev_notify_thread_id` (the union's first int).
/// For SIGEV_THREAD we need the function-pointer slot at the same offset.
#[repr(C)]
struct SigeventThread {
    sigev_value: libc::sigval,
    sigev_signo: libc::c_int,
    sigev_notify: libc::c_int,
    /// SIGEV_THREAD: callback invoked in a new thread.
    sigev_notify_function: extern "C" fn(libc::sigval),
    /// Optional pthread_attr_t* for the spawned thread (null = defaults).
    sigev_notify_attributes: *mut libc::pthread_attr_t,
    _pad: [u32; 8],
}

// SAFETY: SigeventThread contains a raw pointer but is only used as
// an immutable reference passed to mq_notify, which does not store it.
unsafe impl Send for SigeventThread {}
unsafe impl Sync for SigeventThread {}

static MQD_RAW: AtomicI32 = AtomicI32::new(-1);

extern "C" fn thread_callback(_sv: libc::sigval) {
    let mqd_raw = MQD_RAW.load(Ordering::Acquire);
    let attr = unsafe {
        let mut a = std::mem::MaybeUninit::<libc::mq_attr>::uninit();
        libc::mq_getattr(mqd_raw, a.as_mut_ptr());
        a.assume_init()
    };
    let msgsize = attr.mq_msgsize as usize;
    let mut buf = vec![0u8; msgsize];
    let mut prio = 0u32;
    loop {
        // SAFETY: mqd_raw is a valid non-blocking message queue descriptor.
        let n = unsafe { libc::mq_receive(mqd_raw, buf.as_mut_ptr().cast(), msgsize, &mut prio) };
        if n < 0 {
            break;
        }
        let n = n as usize;
        println!(
            "priority={prio} msg={:?}",
            String::from_utf8_lossy(&buf[..n])
        );
    }
    // Re-register for the next notification.
    let sev = SigeventThread {
        // sival_ptr overlaps sival_int in the C union; store mqd as pointer-width integer.
        sigev_value: libc::sigval {
            sival_ptr: mqd_raw as usize as *mut libc::c_void,
        },
        sigev_signo: 0,
        sigev_notify: libc::SIGEV_THREAD,
        sigev_notify_function: thread_callback,
        sigev_notify_attributes: std::ptr::null_mut(),
        _pad: [0; 8],
    };
    // SAFETY: sev has the correct layout and is valid for SIGEV_THREAD.
    unsafe { libc::mq_notify(mqd_raw, std::ptr::addr_of!(sev).cast()) };
}

fn register_notify_thread(mqd_raw: libc::c_int) -> Result<()> {
    let sev = SigeventThread {
        // sival_ptr overlaps sival_int in the C union; store mqd as pointer-width integer.
        sigev_value: libc::sigval {
            sival_ptr: mqd_raw as usize as *mut libc::c_void,
        },
        sigev_signo: 0,
        sigev_notify: libc::SIGEV_THREAD,
        sigev_notify_function: thread_callback,
        sigev_notify_attributes: std::ptr::null_mut(),
        _pad: [0; 8],
    };
    // SAFETY: sev has correct kernel layout for SIGEV_THREAD on x86_64 Linux.
    let rc = unsafe { libc::mq_notify(mqd_raw, std::ptr::addr_of!(sev).cast()) };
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
    MQD_RAW.store(raw, Ordering::Release);

    register_notify_thread(raw)?;

    // Main thread waits; thread_callback handles messages.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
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

    use super::register_notify_thread;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-mqnotthr", std::process::id())
    }

    #[test]
    fn test_register_thread_notify_succeeds() {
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
        let raw = mqd.as_raw_fd();
        super::MQD_RAW.store(raw, std::sync::atomic::Ordering::Release);
        register_notify_thread(raw).expect("register");
        unsafe { libc::mq_notify(raw, std::ptr::null()) };
        mq_unlink(name.as_str()).ok();
    }
}
