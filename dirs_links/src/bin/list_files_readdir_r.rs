//! TLPI §18.9 — thread-safe directory reading (`readdir_r` analogue).
//!
//! Spawns one thread per directory argument, each with its own `read_dir` handle
//! (independent handles are inherently thread-safe). Results are collected and printed
//! after all threads join.
//!
//! Usage: `list_files_readdir_r [dir...]`
use std::path::PathBuf;
use std::thread;

use anyhow::{Context, Result};

fn list_dir(path: &PathBuf) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(path).with_context(|| format!("read_dir {}", path.display()))? {
        let entry = entry.with_context(|| format!("readdir {}", path.display()))?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let dirs: Vec<PathBuf> = if args.len() > 1 {
        args[1..].iter().map(PathBuf::from).collect()
    } else {
        vec![PathBuf::from(".")]
    };

    let handles: Vec<_> = dirs
        .into_iter()
        .map(|path| {
            thread::spawn(move || {
                let names = list_dir(&path)?;
                Ok::<_, anyhow::Error>((path, names))
            })
        })
        .collect();

    for handle in handles {
        let (path, names) = handle.join().expect("thread panicked")?;
        println!("{}:", path.display());
        for name in names {
            println!("  {name}");
        }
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
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn test_list_dir_returns_sorted_entries() {
        let dir = tempdir().unwrap();
        std::fs::write(dir.path().join("zebra"), b"").unwrap();
        std::fs::write(dir.path().join("apple"), b"").unwrap();
        std::fs::write(dir.path().join("mango"), b"").unwrap();

        let names = list_dir(&dir.path().to_path_buf()).unwrap();
        assert_eq!(names, ["apple", "mango", "zebra"]);
    }

    #[test]
    fn test_list_dir_concurrent_reads() {
        let dir = tempdir().unwrap();
        for i in 0..5 {
            std::fs::write(dir.path().join(format!("file{i}")), b"").unwrap();
        }

        let path = dir.path().to_path_buf();
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let p = path.clone();
                std::thread::spawn(move || list_dir(&p))
            })
            .collect();

        for h in handles {
            let names = h.join().unwrap().unwrap();
            assert_eq!(names.len(), 5);
        }
    }
}
