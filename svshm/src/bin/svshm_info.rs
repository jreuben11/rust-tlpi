//! TLPI §48.4 — Display system-wide `SysV` shared memory info (`svshm_info`).
//!
//! `shmctl(SHM_INFO=14)` is Linux-specific: it returns a `shm_info` struct
//! with live usage counts (segments, pages in RAM, pages swapped) and system
//! limits.  The return value is the highest allocated segment index.
//!
//! `libc` does not export `struct shm_info`; it is defined locally from
//! `<linux/shm.h>` field offsets.
//!
//! Usage: `svshm_info`
use anyhow::Result;

// SHM_INFO value (Linux-specific; not in libc).
const SHM_INFO_CMD: libc::c_int = 14;

// shm_info as defined in <linux/shm.h> — 48 bytes on x86-64.
#[repr(C)]
struct ShmInfo {
    used_ids: libc::c_int,
    _pad1: [u8; 4],
    shm_tot: libc::c_ulong,
    shm_rss: libc::c_ulong,
    shm_swp: libc::c_ulong,
    swap_attempts: libc::c_ulong,
    swap_successes: libc::c_ulong,
}

fn shm_info() -> Result<(libc::c_int, ShmInfo)> {
    let mut info: ShmInfo = unsafe { std::mem::zeroed() };
    // SAFETY: SHM_INFO writes a shm_info struct; cast is correct for Linux x86-64.
    let max_idx =
        unsafe { libc::shmctl(0, SHM_INFO_CMD, (&raw mut info).cast::<libc::shmid_ds>()) };
    if max_idx == -1 {
        return Err(anyhow::anyhow!(
            "shmctl SHM_INFO: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok((max_idx, info))
}

fn run() -> Result<()> {
    let (max_idx, info) = shm_info()?;
    println!("max segment index: {max_idx}");
    println!("used_ids:   {}", info.used_ids);
    println!("shm_tot:    {} pages", info.shm_tot);
    println!("shm_rss:    {} pages in RAM", info.shm_rss);
    println!("shm_swp:    {} pages swapped", info.shm_swp);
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
    use super::shm_info;

    #[test]
    fn test_shm_info_succeeds() {
        let (max_idx, _info) = shm_info().expect("shm_info");
        assert!(max_idx >= 0);
    }
}
