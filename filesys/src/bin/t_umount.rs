//! TLPI §14.9 — `umount2(2)` with `MNT_DETACH` `[A]`.
//!
//! `umount(2)` removes a filesystem from the directory tree.  `umount2(2)`
//! extends it with flags:
//!   `MNT_FORCE`  — force unmount even if the filesystem is busy (NFS only)
//!   `MNT_DETACH` — lazy unmount: detach immediately, clean up when last user goes away
//!   `MNT_EXPIRE` — mark mount as expired (second call actually unmounts)
//!   `UMOUNT_NOFOLLOW` — don't follow symlinks in target path
//!
//! Requires `CAP_SYS_ADMIN`.
//!
//! Usage: `t_umount <target> [--force|--detach|--expire]`
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!("Usage: {} <target> [--force|--detach|--expire]", args[0]);
    }
    let target = std::ffi::CString::new(args[1].as_str()).context("target")?;

    let mut flags: libc::c_int = 0;
    for flag in &args[2..] {
        match flag.as_str() {
            "--force" => flags |= libc::MNT_FORCE,
            "--detach" => flags |= libc::MNT_DETACH,
            "--expire" => flags |= libc::MNT_EXPIRE,
            other => eprintln!("Warning: unknown flag: {other}"),
        }
    }

    println!("Unmounting {} (flags=0x{flags:x})", args[1]);

    // SAFETY: umount2(2) requires CAP_SYS_ADMIN; target is a valid C string.
    let ret = unsafe { libc::umount2(target.as_ptr(), flags) };
    anyhow::ensure!(
        ret == 0,
        "umount2({}): {}",
        args[1],
        std::io::Error::last_os_error()
    );

    println!("Unmount succeeded");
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
    #[test]
    fn test_mnt_detach_flag_is_nonzero() {
        assert_ne!(libc::MNT_DETACH, 0);
        assert_ne!(libc::MNT_FORCE, 0);
    }

    #[test]
    fn test_umount_nonexistent_returns_error() {
        // Unmounting a non-existent path should fail immediately (no privilege needed to check).
        let path = std::ffi::CString::new("/nonexistent_mount_point_xyz").unwrap();
        let ret = unsafe { libc::umount2(path.as_ptr(), libc::MNT_DETACH) };
        assert_eq!(ret, -1, "should fail");
    }
}
