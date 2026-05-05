//! TLPI §14.9 — Attach a detached mount via `move_mount(2)` (Linux 5.2+) `[A]`.
//!
//! `move_mount(2)` attaches an existing mount to a new location, or places a
//! previously detached mount (obtained from `open_tree(2)` or `fsmount(2)`)
//! into the filesystem tree.  This two-step open/attach workflow decouples
//! mount creation from mount attachment, allowing configuration between steps.
//!
//! The program clones `<source_path>` with `open_tree`, producing a detached
//! fd, then calls `move_mount` with `MOVE_MOUNT_F_EMPTY_PATH` to attach that
//! fd at `<target_path>`.  Both operations require `CAP_SYS_ADMIN`.
//!
//! Usage: `move_mount <source_path> <target_path>`
use anyhow::{Context, Result, bail};
use rustix::fd::AsRawFd;
use rustix::fs::CWD;
use rustix::mount::{MoveMountFlags, OpenTreeFlags, move_mount, open_tree};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        bail!("Usage: {} <source_path> <target_path>", args[0]);
    }

    let source = &args[1];
    let target = &args[2];

    // Step 1: obtain a detached copy of the mount at source_path.
    let tree_fd = open_tree(
        CWD,
        source,
        OpenTreeFlags::OPEN_TREE_CLONE | OpenTreeFlags::AT_RECURSIVE,
    )
    .with_context(|| format!("open_tree({source:?})"))?;

    println!("open_tree({source:?}) → fd {}", tree_fd.as_raw_fd());

    // Step 2: attach the detached mount to target.
    // MOVE_MOUNT_F_EMPTY_PATH allows from_pathname to be empty — the source
    // is identified solely by tree_fd (the detached mount fd).
    move_mount(
        &tree_fd,
        "",
        CWD,
        target,
        MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
    )
    .with_context(|| format!("move_mount(fd → {target:?})"))?;

    println!("move_mount: attached at {target:?}");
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
    use rustix::mount::{MoveMountFlags, OpenTreeFlags, open_tree};

    #[test]
    fn test_move_mount_flags_construction() {
        // Verify that combining MoveMountFlags bitflags does not panic.
        let flags = MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH;
        assert!(flags.contains(MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH));
    }

    #[test]
    fn test_move_mount_invalid_source() {
        // A nonexistent source must fail at the open_tree stage.
        let result = open_tree(
            CWD,
            "/nonexistent_source_path_abc123",
            OpenTreeFlags::OPEN_TREE_CLONE,
        );
        assert!(result.is_err());
    }

    #[test]
    #[ignore = "requires CAP_SYS_ADMIN inside a mount namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_move_mount_requires_destructive_guard() {
        if std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_err() {
            return;
        }
        // With TLPI_ALLOW_DESTRUCTIVE, exercise open_tree on /tmp; skip the
        // actual move_mount since we lack a guaranteed target mount point here.
        let fd = open_tree(
            CWD,
            "/tmp",
            OpenTreeFlags::OPEN_TREE_CLONE | OpenTreeFlags::AT_RECURSIVE,
        )
        .expect("open_tree on /tmp should succeed");
        assert!(fd.as_raw_fd() > 0);
    }
}
