//! TLPI §22.11 — `signalfd(2)`: receive signals via a file descriptor.
//!
//! Creates a `signalfd` for SIGUSR1, blocks the signal, self-sends it, then
//! reads the `signalfd_siginfo` struct from the fd.
use anyhow::{Context, Result};

fn main() -> Result<()> {
    // Block SIGUSR1 before creating signalfd so no default action fires.
    let mut mask: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&raw mut mask);
        libc::sigaddset(&raw mut mask, libc::SIGUSR1);
        libc::sigprocmask(libc::SIG_BLOCK, &raw const mask, std::ptr::null_mut());
    }

    // Create signalfd watching SIGUSR1.
    let sfd = unsafe { libc::signalfd(-1, &raw const mask, libc::SFD_CLOEXEC) };
    if sfd == -1 {
        return Err(anyhow::anyhow!("signalfd: {}", std::io::Error::last_os_error()));
    }

    println!("signalfd created (fd={sfd}); self-sending SIGUSR1…");
    // SAFETY: kill/getpid always safe.
    unsafe { libc::kill(libc::getpid(), libc::SIGUSR1) };

    let mut info: libc::signalfd_siginfo = unsafe { std::mem::zeroed() };
    let n = unsafe {
        libc::read(
            sfd,
            std::ptr::addr_of_mut!(info).cast(),
            std::mem::size_of::<libc::signalfd_siginfo>(),
        )
    };
    anyhow::ensure!(
        n == isize::try_from(std::mem::size_of::<libc::signalfd_siginfo>()).unwrap(),
        "short read from signalfd"
    );

    println!(
        "Read signal {} from signalfd (ssi_pid={})",
        info.ssi_signo, info.ssi_pid
    );

    unsafe { libc::close(sfd) };
    drop(
        std::fs::File::open("/dev/null").context("dummy open to satisfy Rust drop")
    );
    Ok(())
}
