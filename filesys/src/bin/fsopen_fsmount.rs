//! TLPI §14.9 — Full new-API mount sequence: `fsopen` + `fsconfig` + `fsmount` (Linux 5.2+) `[A]`.
//!
//! The new mount API replaces the monolithic `mount(2)` with a pipeline of
//! smaller, composable syscalls:
//!
//! 1. `fsopen("tmpfs", FSOPEN_CLOEXEC)` — open a filesystem context fd.
//! 2. `fsconfig_set_string(ctx, "size", "1m")` — configure a tmpfs size limit.
//! 3. `fsconfig_create(ctx)` — finalise the configuration (creates the fs).
//! 4. `fsmount(ctx, FSMOUNT_CLOEXEC, MountAttrFlags::empty())` — create a
//!    detached mount fd from the configured context.
//! 5. `move_mount(mnt_fd, "", CWD, target, MOVE_MOUNT_F_EMPTY_PATH)` — attach
//!    the detached mount into the filesystem tree.
//!
//! Requires `CAP_SYS_ADMIN`.  Run inside a mount namespace for isolation.
//!
//! Usage: `fsopen_fsmount <target_dir>`
use anyhow::{Context, Result, bail};
use rustix::fd::AsRawFd;
use rustix::fs::CWD;
use rustix::mount::{
    FsMountFlags, FsOpenFlags, MountAttrFlags, MoveMountFlags, fsconfig_create,
    fsconfig_set_string, fsmount, fsopen, move_mount,
};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <target_dir>", args[0]);
    }

    let target = &args[1];

    // Step 1: open a filesystem context for tmpfs.
    // FSOPEN_CLOEXEC ensures the context fd is closed across execve.
    let ctx_fd = fsopen("tmpfs", FsOpenFlags::FSOPEN_CLOEXEC).context("fsopen(\"tmpfs\")")?;
    println!("fsopen(\"tmpfs\") → context fd {}", ctx_fd.as_raw_fd());

    // Step 2: configure the filesystem — set a 1 MiB size limit.
    fsconfig_set_string(&ctx_fd, "size", "1m").context("fsconfig_set_string(size=1m)")?;
    println!("fsconfig: size=1m");

    // Step 3: finalise the context — this is equivalent to FSCONFIG_CMD_CREATE.
    // After this call the context transitions to "created" state; no further
    // fsconfig_set_* calls are permitted.
    fsconfig_create(&ctx_fd).context("fsconfig_create")?;
    println!("fsconfig_create: filesystem created");

    // Step 4: create a detached mount fd from the context.
    // MountAttrFlags::empty() leaves all mount attributes at their defaults.
    let mnt_fd = fsmount(
        &ctx_fd,
        FsMountFlags::FSMOUNT_CLOEXEC,
        MountAttrFlags::empty(),
    )
    .context("fsmount")?;
    println!("fsmount → mount fd {}", mnt_fd.as_raw_fd());

    // Step 5: attach the detached mount at the target directory.
    // MOVE_MOUNT_F_EMPTY_PATH signals that the source is identified by mnt_fd,
    // not by a pathname — the from_pathname argument must be "".
    move_mount(
        &mnt_fd,
        "",
        CWD,
        target,
        MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
    )
    .with_context(|| format!("move_mount(mnt_fd → {target:?})"))?;

    println!("Mounted tmpfs at {target:?}");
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
    use rustix::mount::{FsMountFlags, FsOpenFlags, MountAttrFlags, MoveMountFlags, fsopen};

    #[test]
    fn test_fsopen_tmpfs_flags_construction() {
        // Verify that FsOpenFlags can be built without panicking.
        let flags = FsOpenFlags::FSOPEN_CLOEXEC;
        assert!(flags.contains(FsOpenFlags::FSOPEN_CLOEXEC));
    }

    #[test]
    fn test_fsopen_invalid_fstype() {
        // An unknown filesystem type must be rejected by the kernel.
        let result = fsopen("nonexistent_fs_type_abc123", FsOpenFlags::FSOPEN_CLOEXEC);
        assert!(result.is_err());
    }

    #[test]
    fn test_fsmount_flags_construction() {
        // Verify that FsMountFlags and MountAttrFlags can be combined without panicking.
        let fsmount_flags = FsMountFlags::FSMOUNT_CLOEXEC;
        let attr_flags = MountAttrFlags::empty();
        assert!(fsmount_flags.contains(FsMountFlags::FSMOUNT_CLOEXEC));
        assert!(attr_flags.is_empty());
        // Also spot-check MoveMountFlags used in the attach step.
        let move_flags = MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH;
        assert!(move_flags.contains(MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH));
    }
}
