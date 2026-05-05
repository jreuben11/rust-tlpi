//! TLPI §14.10 — `statvfs(3)` POSIX filesystem information.
//!
//! `statvfs(3)` is the POSIX counterpart to Linux's `statfs(2)`.  It returns
//! similar information (block size, free blocks, inode counts) but uses a
//! portable interface (`f_frsize` for the fundamental block size, `f_flag`
//! for mount flags as `ST_RDONLY`, `ST_NOSUID`, etc.) that works across
//! different UNIX systems.
//!
//! Usage: `t_statvfs <path>`
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <path>", args[0]);
    }
    let path = &args[1];

    // SAFETY: statvfs(3) is a pure read syscall with no side effects.
    let mut st: libc::statvfs64 = unsafe { std::mem::zeroed() };
    let path_cstr = std::ffi::CString::new(path.as_str()).context("CString path")?;
    let ret = unsafe { libc::statvfs64(path_cstr.as_ptr(), &raw mut st) };
    anyhow::ensure!(
        ret == 0,
        "statvfs({path}): {}",
        std::io::Error::last_os_error()
    );

    println!("Path:           {path}");
    println!("Block size:     {}", st.f_bsize);
    println!("Fragment size:  {}", st.f_frsize);
    println!("Total blocks:   {}", st.f_blocks);
    println!("Free blocks:    {}", st.f_bfree);
    println!("Avail blocks:   {}", st.f_bavail);
    println!("Total inodes:   {}", st.f_files);
    println!("Free inodes:    {}", st.f_ffree);

    // Decode mount flags.
    let rdonly = (st.f_flag & libc::ST_RDONLY) != 0;
    let nosuid = (st.f_flag & libc::ST_NOSUID) != 0;
    let nodev = (st.f_flag & libc::ST_NODEV) != 0;
    let noexec = (st.f_flag & libc::ST_NOEXEC) != 0;
    println!(
        "Mount flags:    {}{}{}{}",
        if rdonly { "ST_RDONLY " } else { "" },
        if nosuid { "ST_NOSUID " } else { "" },
        if nodev { "ST_NODEV " } else { "" },
        if noexec { "ST_NOEXEC " } else { "" },
    );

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
    #[test]
    fn test_statvfs_root() {
        let mut st: libc::statvfs64 = unsafe { std::mem::zeroed() };
        let path = std::ffi::CString::new("/").unwrap();
        let ret = unsafe { libc::statvfs64(path.as_ptr(), &raw mut st) };
        assert_eq!(ret, 0, "statvfs(/) should succeed");
        assert!(st.f_blocks > 0);
        assert!(st.f_frsize > 0);
    }
}
