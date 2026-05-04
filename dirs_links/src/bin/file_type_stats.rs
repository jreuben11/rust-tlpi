//! TLPI §18.9 — count file types in a directory tree (`file_type_stats`).
//!
//! Linux exposes file type information in the `d_type` field of `dirent` (when the
//! filesystem supports it) and always via `st_mode` from `lstat(2)`. This program
//! walks a directory tree without following symlinks (`follow_links(false)`) so that
//! symlinks are counted as symlinks rather than as the type of their target. The four
//! categories — regular, directory, symlink, other (device, socket, FIFO, etc.) —
//! correspond directly to the `S_ISREG`, `S_ISDIR`, `S_ISLNK`, and remaining `S_IS*`
//! macros used in the C version. The `walkdir` crate provides the nftw(3)-equivalent
//! recursive traversal with proper error propagation.
//!
//! Usage: `file_type_stats [dir]`
use anyhow::{Context, Result};
use walkdir::WalkDir;

#[derive(Default)]
struct Counts {
    regular: u64,
    dirs: u64,
    symlinks: u64,
    other: u64,
}

impl Counts {
    const fn total(&self) -> u64 {
        self.regular + self.dirs + self.symlinks + self.other
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root = args.get(1).map_or(".", String::as_str);

    let counts = WalkDir::new(root)
        // follow_links(false) means WalkDir uses lstat-equivalent calls so symlinks
        // are reported as type symlink, not as the type of their target. This matches
        // the C nftw() FTW_PHYS flag (physical walk, don't follow symlinks).
        .follow_links(false)
        .into_iter()
        .try_fold(Counts::default(), |mut acc, entry| -> Result<Counts> {
            let entry = entry.with_context(|| format!("walking {root}"))?;
            let ft = entry.file_type();
            if ft.is_file() {
                acc.regular += 1;
            } else if ft.is_dir() {
                acc.dirs += 1;
            } else if ft.is_symlink() {
                acc.symlinks += 1;
            } else {
                // "other" covers block/character devices, FIFOs, sockets, and
                // any future inode types the kernel may introduce.
                acc.other += 1;
            }
            Ok(acc)
        })?;

    println!("Total:        {}", counts.total());
    println!("Regular:      {}", counts.regular);
    println!("Directories:  {}", counts.dirs);
    println!("Symlinks:     {}", counts.symlinks);
    println!("Other:        {}", counts.other);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
