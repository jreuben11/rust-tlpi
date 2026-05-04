//! TLPI §18.9 — thread-safe directory reading (`readdir_r` analogue).
//!
//! The POSIX `readdir(3)` function is not thread-safe because it stores its result in
//! a static buffer shared by all callers of the same `DIR*`. The C solution is
//! `readdir_r(3)` (deprecated in POSIX 2008) which writes into caller-supplied storage.
//! In Rust, the idiomatic equivalent is simply opening a separate `std::fs::read_dir`
//! handle per thread: each handle has its own kernel file description and internal
//! buffer, so concurrent access to the same directory path is naturally safe. This
//! program demonstrates that pattern by spawning one thread per directory argument,
//! collecting names, sorting them, and printing results after all threads join.
//!
//! Usage: `list_files_readdir_r [dir...]`
use std::path::PathBuf;
use std::thread;

use anyhow::{Context, Result};

fn list_dir(path: &PathBuf) -> Result<Vec<String>> {
    let mut names = Vec::new();
    // read_dir opens a new DIR* (getdents64 fd) per call, giving each thread its own
    // independent kernel directory position — no sharing, no synchronisation needed.
    for entry in std::fs::read_dir(path).with_context(|| format!("read_dir {}", path.display()))? {
        let entry = entry.with_context(|| format!("readdir {}", path.display()))?;
        // file_name() returns an OsString; into_owned() copies it so we can move it
        // out of the DirEntry which borrows from the read_dir iterator.
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    // Sort for deterministic output; kernel returns entries in hash/creation order.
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
