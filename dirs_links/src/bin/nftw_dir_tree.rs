//! TLPI §18.9 — `nftw(3)` recursive tree walk (`nftw_dir_tree`).
//!
//! `nftw(3)` ("file tree walk") is a POSIX function that performs a depth-first
//! traversal of a directory tree, invoking a callback for each entry. It provides
//! flags like `FTW_PHYS` (physical walk, don't follow symlinks) and `FTW_DEPTH`
//! (post-order traversal for directories). The Rust equivalent here uses the
//! `walkdir` crate, which provides equivalent functionality: `follow_links(false)`
//! matches `FTW_PHYS`, depth is tracked via `entry.depth()`, and the iterator
//! produces entries in pre-order (parent directory before its children), matching
//! the default nftw behaviour. File type indicators (d/l/f) reproduce the output
//! format of the TLPI C example.
//!
//! Usage: `nftw_dir_tree [dir]`
use anyhow::{Context, Result};
use walkdir::WalkDir;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root = args.get(1).map_or(".", String::as_str);

    for entry in WalkDir::new(root) {
        let entry = entry.with_context(|| format!("walking {root}"))?;
        // depth() returns 0 for the root itself, 1 for its direct children, etc.
        // Multiplying by 2 spaces produces a visually clear indented tree.
        let depth = entry.depth();
        let ft = entry.file_type();
        // Single-character type indicator mirrors the C nftw callback's typeflag arg.
        let indicator = if ft.is_dir() {
            "d"
        } else if ft.is_symlink() {
            // Symlinks are reported without following; the target is not visited
            // unless follow_links(true) is set (matching nftw FTW_PHYS absence).
            "l"
        } else {
            "f"
        };
        println!(
            "{}{} {}",
            "  ".repeat(depth),
            indicator,
            entry.path().display()
        );
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
