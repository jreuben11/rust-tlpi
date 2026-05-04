//! TLPI §19 (supplement) — Random directory-tree modifier for inotify stress tests.
//!
//! Repeatedly creates, deletes, or renames subdirectories under the root given
//! on the command line. Used together with `inotify_dtree` to verify that the
//! watch cache stays consistent under heavy churn.
//!
//! Each iteration picks one of: create a new dir, delete an existing one, or
//! rename one dir to another name. A brief `sleep` between operations keeps
//! the inotify queue from overflowing.
//!
//! Usage: `rand_dtree root [iterations [delay_ms]]`  `[B]`
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};

fn collect_dirs(root: &std::path::Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let Ok(rd) = std::fs::read_dir(root) else {
        return dirs;
    };
    for entry in rd.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            dirs.push(entry.path());
            dirs.extend(collect_dirs(&entry.path()));
        }
    }
    dirs
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let root: PathBuf = args
        .next()
        .map(PathBuf::from)
        .context("Usage: rand_dtree root [iterations [delay_ms]]")?;
    if !root.is_dir() {
        bail!("{} is not a directory", root.display());
    }
    let iterations: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(20);
    let delay_ms: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(50);

    let delay = Duration::from_millis(delay_ms);
    let mut counter: u64 = 0;

    for i in 0..iterations {
        let dirs = collect_dirs(&root);
        // Use iteration index + counter as simple pseudo-random selector.
        let choice = (i + usize::try_from(counter).unwrap_or(0)) % 3;

        match choice {
            0 => {
                // Create a new subdirectory under root or a random existing dir.
                let parent = if dirs.is_empty() || i % 2 == 0 {
                    root.clone()
                } else {
                    dirs[i % dirs.len()].clone()
                };
                let new_dir = parent.join(format!("rdt_{i}_{counter}"));
                std::fs::create_dir(&new_dir)
                    .with_context(|| format!("create_dir({})", new_dir.display()))?;
                println!("create {}", new_dir.display());
                counter += 1;
            }
            1 => {
                // Delete one of the existing dirs (preferring leaves).
                if let Some(d) = dirs.last() {
                    std::fs::remove_dir_all(d)
                        .with_context(|| format!("remove_dir({})", d.display()))?;
                    println!("delete {}", d.display());
                    counter += 1;
                }
            }
            _ => {
                // Rename one dir to another name in the same parent.
                if dirs.len() >= 2 {
                    let src = &dirs[i % dirs.len()];
                    let dst = src.with_file_name(format!("rdt_mv_{i}_{counter}"));
                    std::fs::rename(src, &dst).with_context(|| {
                        format!("rename({} → {})", src.display(), dst.display())
                    })?;
                    println!("rename {} → {}", src.display(), dst.display());
                    counter += 1;
                }
            }
        }
        std::thread::sleep(delay);
    }
    println!("rand_dtree: {counter} operations on {}", root.display());
    Ok(())
}
