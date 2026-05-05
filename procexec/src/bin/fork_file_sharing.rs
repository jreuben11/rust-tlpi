//! TLPI §24.2 — After `fork(2)`, parent and child share the same open-file description.
//!
//! `fork(2)` duplicates the parent's file-descriptor table, but both the parent
//! and child fd entries point at the *same* kernel open-file description (struct
//! `file` in the kernel). That means they share the same file offset, status
//! flags, and access mode. A `write(2)` in the child advances the shared offset,
//! so the parent's next write starts where the child left off. This is different
//! from two independent `open(2)` calls on the same file, which would create
//! separate file descriptions with independent offsets.
//!
//! Key syscalls: `fork(2)`, `open(2)` with `O_TMPFILE`, `write(2)`, `lseek(2)`.
//!
//! Usage: `fork_file_sharing`
use std::io::{Read, Seek, SeekFrom, Write};

use anyhow::{Context, Result};
use nix::unistd::{ForkResult, fork};
use rustix::fs::{Mode, OFlags, open};

fn main() -> Result<()> {
    // `O_TMPFILE` creates an unlinked anonymous inode in the given directory;
    // it is never visible in the filesystem and is automatically deleted when
    // all file descriptions referencing it are closed.
    // Use /dev/shm (tmpfs) instead of /tmp: overlayfs (Docker default storage
    // driver) does not implement the vfs tmpfile operation, returning EOPNOTSUPP.
    let mut file = std::fs::File::from(
        open(
            "/dev/shm",
            OFlags::RDWR | OFlags::TMPFILE,
            Mode::from_raw_mode(0o600),
        )
        .context("O_TMPFILE open")?,
    );

    // SAFETY: fork is safe in a single-threaded process.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            writeln!(file, "child").context("child write")?;
            // SAFETY: _exit avoids running destructors after fork.
            unsafe { libc::_exit(0) };
        }
        ForkResult::Parent { child } => {
            // Wait for the child to finish writing before the parent writes, so
            // output ordering is deterministic in this demonstration.
            nix::sys::wait::waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            // The parent's `file` offset was advanced by the child's `write(2)`
            // because both share the same open-file description.
            writeln!(file, "parent").context("parent write")?;

            // Seek to the beginning to read both writes back.
            file.seek(SeekFrom::Start(0)).context("seek")?;
            let mut contents = String::new();
            file.read_to_string(&mut contents).context("read")?;

            println!("File contents:\n{contents}");
            assert!(contents.contains("child"), "missing child write");
            assert!(contents.contains("parent"), "missing parent write");
            println!("Both writes present — shared file description confirmed.");
        }
    }
    Ok(())
}
