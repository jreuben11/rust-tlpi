//! TLPI §24.2 — After `fork(2)` parent and child share the same open-file
//! description (and hence file offset).
//!
//! Creates an anonymous temp file via `O_TMPFILE`, writes from both parent
//! and child via the shared fd, then verifies both strings appear.
use std::io::{Read, Seek, SeekFrom, Write};

use anyhow::{Context, Result};
use nix::unistd::{ForkResult, fork};
use rustix::fs::{Mode, OFlags, open};

fn main() -> Result<()> {
    // O_TMPFILE creates an anonymous file not visible in the filesystem.
    let mut file = std::fs::File::from(
        open(
            "/tmp",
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
            nix::sys::wait::waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            writeln!(file, "parent").context("parent write")?;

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
