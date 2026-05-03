//! TLPI §22.10 — `sigwaitinfo(2)`: synchronously wait for a signal.
//!
//! Blocks SIGUSR1, self-sends it, then calls `sigwaitinfo` to collect it.
use anyhow::Result;

fn main() -> Result<()> {
    // Block SIGUSR1 so the self-send is pending until sigwaitinfo collects it.
    let mut mask: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&raw mut mask);
        libc::sigaddset(&raw mut mask, libc::SIGUSR1);
        libc::sigprocmask(libc::SIG_BLOCK, &raw const mask, std::ptr::null_mut());
    }

    println!("SIGUSR1 blocked; self-sending…");
    unsafe { libc::kill(libc::getpid(), libc::SIGUSR1) };

    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let signo = unsafe { libc::sigwaitinfo(&raw const mask, &raw mut info) };
    if signo == -1 {
        return Err(anyhow::anyhow!(
            "sigwaitinfo: {}",
            std::io::Error::last_os_error()
        ));
    }
    println!("sigwaitinfo returned signal {signo} (si_pid={})", unsafe {
        info.si_pid()
    });
    Ok(())
}
