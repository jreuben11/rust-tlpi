//! TLPI §15.1 — `stat(2)` and `lstat(2)`: inspecting file metadata.
//!
//! `stat(2)` returns the `struct stat` for a file: size, permissions, link count,
//! timestamps, device/inode numbers, and more. It follows symlinks; `lstat(2)`
//! returns information about the symlink itself rather than its target.
//!
//! Notable fields:
//!   - `st_ino`: the inode number — unique within a filesystem, reused after deletion.
//!   - `st_nlink`: hard-link count; drops to 0 when the file is fully unlinked.
//!   - `st_mode`: file type + permission bits; file type is in the upper 4 bits.
//!   - `st_size`: logical byte size (for regular files and symlinks).
//!   - `st_blocks`: 512-byte blocks actually allocated (can be 0 for sparse files).
//!   - `st_atime`/`st_mtime`/`st_ctime`: access / data-modification / inode-change times.
//!
//! Key syscalls: `stat(2)`, `lstat(2)`.
//! Usage: `t_stat file...`
use anyhow::{Context, Result};
use rustix::fs::{FileType, lstat, stat};

const fn file_type_str(ft: FileType) -> &'static str {
    match ft {
        FileType::RegularFile => "regular file",
        FileType::Directory => "directory",
        FileType::Symlink => "symbolic link",
        FileType::BlockDevice => "block device",
        FileType::CharacterDevice => "character device",
        FileType::Fifo => "FIFO/pipe",
        FileType::Socket => "socket",
        FileType::Unknown => "unknown",
    }
}

fn print_stat(path: &str, follow: bool) -> Result<()> {
    // `lstat` does not follow symlinks — it returns the symlink's own metadata.
    let st = if follow {
        stat(path).with_context(|| format!("stat({path})"))?
    } else {
        lstat(path).with_context(|| format!("lstat({path})"))?
    };

    let ft = FileType::from_raw_mode(st.st_mode);
    println!("File: {path}");
    println!("  Type:          {}", file_type_str(ft));
    // `st_dev` encodes major:minor device numbers; split by convention (not portable).
    println!("  Device:        {},{}", st.st_dev >> 8, st.st_dev & 0xff);
    println!("  Inode:         {}", st.st_ino);
    // `st_mode` upper 4 bits are file type; lower 12 are permissions + SUID/SGID/sticky.
    println!("  Mode:          {:o}", st.st_mode);
    println!("  Links:         {}", st.st_nlink);
    println!("  UID/GID:       {}/{}", st.st_uid, st.st_gid);
    // `st_size` is the logical size; for a sparse file it may far exceed `st_blocks*512`.
    println!("  Size:          {}", st.st_size);
    // `st_blocks` counts 512-byte allocation units, regardless of filesystem block size.
    println!("  Blocks:        {}", st.st_blocks);
    println!("  Block size:    {}", st.st_blksize);
    // `ctime` is updated on any metadata change (chmod, chown, link, write …), not just
    // on explicit timestamp modification — it is NOT the creation time.
    println!("  atime:         {}", st.st_atime);
    println!("  mtime:         {}", st.st_mtime);
    println!("  ctime:         {}", st.st_ctime);

    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} file...", args[0]);
    for path in &args[1..] {
        print_stat(path, false)?;
    }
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
    use super::*;

    #[test]
    fn test_file_type_str_variants() {
        assert_eq!(file_type_str(FileType::RegularFile), "regular file");
        assert_eq!(file_type_str(FileType::Directory), "directory");
        assert_eq!(file_type_str(FileType::Symlink), "symbolic link");
        assert_eq!(file_type_str(FileType::Unknown), "unknown");
    }
}
