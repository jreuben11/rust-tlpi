//! TLPI §49.2 — Walk and display the cgroup v2 hierarchy.
//!
//! Cgroup v2 (Linux 4.5+) exposes all cgroup state under a single unified
//! hierarchy mounted at `/sys/fs/cgroup` (on systemd systems).  Each directory
//! is a cgroup; the files inside control resource limits and report usage.
//!
//! This binary recursively walks the cgroup hierarchy from a root (defaulting
//! to `/sys/fs/cgroup`) and prints each cgroup path with its `cgroup.controllers`
//! (the set of resource controllers active in that cgroup).
//!
//! Usage: `view_v2_cgroups [root]`
use anyhow::Result;

fn walk_cgroups(path: &std::path::Path, depth: usize) -> Result<()> {
    let indent = "  ".repeat(depth);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let display = if depth == 0 {
        path.display().to_string()
    } else {
        name.into_owned()
    };

    // Read controllers for this cgroup (may not exist for root).
    let controllers = std::fs::read_to_string(path.join("cgroup.controllers")).unwrap_or_default();
    let controllers = controllers.trim();

    if controllers.is_empty() {
        println!("{indent}{display}/");
    } else {
        println!("{indent}{display}/  [{controllers}]");
    }

    // Recurse into subdirectories only (not files); skip unreadable dirs silently.
    let read_result = std::fs::read_dir(path);
    let Ok(dir) = read_result else {
        return Ok(());
    };
    let mut entries: Vec<_> = dir
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);

    for entry in entries {
        walk_cgroups(&entry.path(), depth + 1)?;
    }

    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root = if args.len() >= 2 {
        std::path::PathBuf::from(&args[1])
    } else {
        std::path::PathBuf::from("/sys/fs/cgroup")
    };

    if !root.exists() {
        anyhow::bail!("{}: not found (cgroup v2 not mounted?)", root.display());
    }

    walk_cgroups(&root, 0)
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
    fn test_cgroupv2_root_exists() {
        // On a cgroup v2 system, /sys/fs/cgroup should be present.
        let path = std::path::Path::new("/sys/fs/cgroup");
        // Skip silently if not mounted (container/CI environment).
        if path.exists() {
            assert!(path.is_dir(), "/sys/fs/cgroup should be a directory");
        }
    }

    #[test]
    fn test_walk_on_tmp() {
        // Walk a known readable directory to exercise the walk logic.
        let r = super::walk_cgroups(std::path::Path::new("/tmp"), 0);
        assert!(r.is_ok(), "walk /tmp: {r:?}");
    }
}
