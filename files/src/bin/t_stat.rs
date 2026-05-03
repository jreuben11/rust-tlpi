/// TLPI §15.1 — `stat(2)`, `lstat(2)`: display all fields of `struct stat`.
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
    let st = if follow {
        stat(path).with_context(|| format!("stat({path})"))?
    } else {
        lstat(path).with_context(|| format!("lstat({path})"))?
    };

    let ft = FileType::from_raw_mode(st.st_mode);
    println!("File: {path}");
    println!("  Type:          {}", file_type_str(ft));
    println!("  Device:        {},{}", st.st_dev >> 8, st.st_dev & 0xff);
    println!("  Inode:         {}", st.st_ino);
    println!("  Mode:          {:o}", st.st_mode);
    println!("  Links:         {}", st.st_nlink);
    println!("  UID/GID:       {}/{}", st.st_uid, st.st_gid);
    println!("  Size:          {}", st.st_size);
    println!("  Blocks:        {}", st.st_blocks);
    println!("  Block size:    {}", st.st_blksize);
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
