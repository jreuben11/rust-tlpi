//! TLPI §52.6 — Persistent `mq_notify` via thread re-registration (`mq_notify_via_thread`).
//!
//! The thread callback invoked by `SIGEV_THREAD` drains the queue and
//! immediately re-registers for the next notification before returning.
//! This ensures continuous notification without a gap.  The main thread
//! simply sleeps; all message handling happens in the spawned callback threads.
//!
//! Usage: `mq_notify_via_thread /mq-name`
use std::sync::atomic::{AtomicI32, Ordering};

use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_open};
use nix::sys::stat::Mode;

static MQD_RAW: AtomicI32 = AtomicI32::new(-1);

/// glibc/kernel `sigevent` with SIGEV_THREAD layout on x86_64 Linux.
#[repr(C)]
struct SigeventThread {
    sigev_value: libc::sigval,
    sigev_signo: libc::c_int,
    sigev_notify: libc::c_int,
    sigev_notify_function: extern "C" fn(libc::sigval),
    sigev_notify_attributes: *mut libc::pthread_attr_t,
    _pad: [u32; 8],
}

// SAFETY: only used as a const value passed to mq_notify.
unsafe impl Send for SigeventThread {}
unsafe impl Sync for SigeventThread {}

fn do_register(mqd_raw: libc::c_int) {
    let sev = SigeventThread {
        // sival_ptr overlaps sival_int in the C union; cast i32 to usize to store the mqd.
        sigev_value: libc::sigval {
            sival_ptr: mqd_raw as usize as *mut libc::c_void,
        },
        sigev_signo: 0,
        sigev_notify: libc::SIGEV_THREAD,
        sigev_notify_function: thread_fn,
        sigev_notify_attributes: std::ptr::null_mut(),
        _pad: [0; 8],
    };
    // SAFETY: sev matches the kernel struct layout for SIGEV_THREAD on x86_64.
    unsafe { libc::mq_notify(mqd_raw, std::ptr::addr_of!(sev).cast()) };
}

extern "C" fn thread_fn(_sv: libc::sigval) {
    let mqd_raw = MQD_RAW.load(Ordering::Acquire);

    // Re-register first to avoid missing messages that arrive after we drain.
    do_register(mqd_raw);

    let mut attr = std::mem::MaybeUninit::<libc::mq_attr>::uninit();
    // SAFETY: mqd_raw is valid; mq_getattr fills attr.
    unsafe { libc::mq_getattr(mqd_raw, attr.as_mut_ptr()) };
    let msgsize = unsafe { attr.assume_init().mq_msgsize } as usize;

    let mut buf = vec![0u8; msgsize];
    let mut prio = 0u32;
    loop {
        // SAFETY: mqd_raw is non-blocking; EAGAIN means queue is empty.
        let n = unsafe { libc::mq_receive(mqd_raw, buf.as_mut_ptr().cast(), msgsize, &mut prio) };
        if n < 0 {
            break;
        }
        println!(
            "priority={prio} msg={:?}",
            String::from_utf8_lossy(&buf[..n as usize])
        );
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
    let raw = mqd.as_raw_fd();
    MQD_RAW.store(raw, Ordering::Release);
    do_register(raw);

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
    // Integration test — requires a writer process; covered by manual testing.
}
