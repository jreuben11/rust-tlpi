//! TLPI §14.10 — `statfs(2)` filesystem information.
//!
//! `statfs(2)` returns information about the filesystem containing a given
//! path: total/free blocks, inode counts, block size, and a filesystem-type
//! identifier (`f_type`).  This is the Linux-specific syscall; POSIX programs
//! use `statvfs(3)` instead.
//!
//! Usage: `t_statfs <path>`
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <path>", args[0]);
    }
    let path = &args[1];

    let st = rustix::fs::statfs(path).with_context(|| format!("statfs({path})"))?;

    println!("Path:            {path}");
    // f_type is a Linux-specific magic number identifying the filesystem type.
    println!("Filesystem type: 0x{:08x}", st.f_type);
    println!("Block size:      {} bytes", st.f_bsize);
    println!("Total blocks:    {}", st.f_blocks);
    println!("Free blocks:     {}", st.f_bfree);
    println!("Avail blocks:    {}", st.f_bavail);
    println!("Total inodes:    {}", st.f_files);
    println!("Free inodes:     {}", st.f_ffree);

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
    fn test_statfs_root() {
        let st = rustix::fs::statfs("/").unwrap();
        assert!(st.f_blocks > 0, "root fs should have blocks");
        assert!(st.f_bsize > 0, "block size should be positive");
    }

    #[test]
    fn test_statfs_proc() {
        let st = rustix::fs::statfs("/proc").unwrap();
        // procfs has f_type = 0x9fa0 (PROC_SUPER_MAGIC)
        assert_ne!(st.f_type, 0, "procfs f_type should be non-zero");
    }
}
