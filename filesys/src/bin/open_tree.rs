//! TLPI §14.9 — Clone a mount point via `open_tree(2)` (Linux 5.2+) `[A]`.
//!
//! `open_tree(2)` opens a file descriptor that refers to a detached copy of
//! the mount rooted at the given path.  With `OPEN_TREE_CLONE`, the kernel
//! creates a new, private copy of the mount tree; the clone is invisible in
//! the filesystem namespace until explicitly attached via `move_mount(2)`.
//! `AT_RECURSIVE` makes the clone include all submounts beneath the root.
//! The resulting fd is closed automatically on drop via `OwnedFd`.
//!
//! Requires `CAP_SYS_ADMIN` (or an appropriate user namespace).  Run inside
//! a mount namespace for safe experimentation.
//!
//! Usage: `open_tree <path>`
use anyhow::{Result, bail};
use rustix::fd::AsRawFd;
use rustix::fs::CWD;
use rustix::mount::{OpenTreeFlags, open_tree};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <path>", args[0]);
    }

    let path = &args[1];

    // OPEN_TREE_CLONE creates a detached copy; AT_RECURSIVE includes submounts.
    // The clone is not yet visible in the directory tree — attach with move_mount.
    let fd = open_tree(
        CWD,
        path,
        OpenTreeFlags::OPEN_TREE_CLONE | OpenTreeFlags::AT_RECURSIVE,
    )?;

    println!("open_tree({path:?}) succeeded: fd={}", fd.as_raw_fd());
    // fd is closed here on drop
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
    use rustix::fd::AsRawFd;
    use rustix::fs::CWD;
    use rustix::mount::{OpenTreeFlags, open_tree};

    #[test]
    fn test_open_tree_invalid_path_returns_error() {
        // A nonexistent path must fail; do not assert on the specific errno
        // since the kernel may return ENOENT or EPERM depending on capabilities.
        let result = open_tree(
            CWD,
            "/nonexistent_path_that_cannot_exist_abc123",
            OpenTreeFlags::OPEN_TREE_CLONE,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_open_tree_flags_construction() {
        // Verify that combining OpenTreeFlags bitflags does not panic.
        let flags = OpenTreeFlags::OPEN_TREE_CLONE | OpenTreeFlags::AT_RECURSIVE;
        assert!(flags.contains(OpenTreeFlags::OPEN_TREE_CLONE));
        assert!(flags.contains(OpenTreeFlags::AT_RECURSIVE));
    }

    #[test]
    #[ignore = "requires CAP_SYS_ADMIN inside a mount namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_open_tree_on_tmp() {
        if std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_err() {
            return;
        }
        // /tmp is guaranteed to exist; clone its mount and verify fd is valid.
        let fd = open_tree(
            CWD,
            "/tmp",
            OpenTreeFlags::OPEN_TREE_CLONE | OpenTreeFlags::AT_RECURSIVE,
        )
        .expect("open_tree on /tmp should succeed with CAP_SYS_ADMIN");
        assert!(fd.as_raw_fd() > 0);
    }
}
