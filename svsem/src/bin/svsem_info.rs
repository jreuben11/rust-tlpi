//! TLPI §47.5 — Display system-wide `SysV` semaphore info (`svsem_info`).
//!
//! `semctl(SEM_INFO=19)` is a Linux-specific command that returns a `seminfo`
//! struct with current usage counts (live semaphore sets, live semaphores) and
//! the kernel's compile-time limits.  The return value is the highest allocated
//! semaphore set index (useful for iterating all sets via `SEM_STAT`).
//!
//! Usage: `svsem_info`
use anyhow::Result;

// SEM_INFO is Linux-specific and not exported by libc.
const SEM_INFO: libc::c_int = 19;

fn sem_info() -> Result<(libc::c_int, libc::seminfo)> {
    let mut info: libc::seminfo = unsafe { std::mem::zeroed() };
    // SAFETY: SEM_INFO writes a seminfo struct; cast is correct for Linux.
    let max_idx = unsafe { libc::semctl(0, 0, SEM_INFO, (&raw mut info).cast::<libc::seminfo>()) };
    if max_idx == -1 {
        return Err(anyhow::anyhow!(
            "semctl SEM_INFO: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok((max_idx, info))
}

fn run() -> Result<()> {
    let (max_idx, info) = sem_info()?;
    println!("max semaphore set index: {max_idx}");
    println!("semmni (max sets):   {}", info.semmni);
    println!("semmns (max sems):   {}", info.semmns);
    println!("semmsl (max/set):    {}", info.semmsl);
    println!("semopm (max ops):    {}", info.semopm);
    println!("semvmx (max val):    {}", info.semvmx);
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::sem_info;

    #[test]
    fn test_sem_info_limits_nonzero() {
        let (_, info) = sem_info().expect("sem_info");
        assert!(info.semmni > 0);
        assert!(info.semmns > 0);
    }
}
