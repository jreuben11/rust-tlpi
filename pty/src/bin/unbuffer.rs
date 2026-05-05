//! TLPI §64.7 — Force a command's stdout to be unbuffered via a pty slave.
//!
//! When a program's stdout is connected to a pipe or regular file, the C
//! `stdio` library uses fully-buffered mode (block I/O), so output is not
//! flushed until the buffer is full or the program exits.  By connecting the
//! child's stdout to a pty slave (which is a terminal device), the kernel
//! reports `isatty(stdout) == true`, causing `stdio` to use line-buffered
//! mode — output appears immediately after each newline.
//!
//! The parent reads from the master pty and relays data to its own stdout so
//! the user still sees the output in real time.  Only stdout is redirected;
//! stdin and stderr remain connected to the calling terminal.
//!
//! Usage: `unbuffer <command> [arg...]`
use std::ffi::CString;
use std::io::Write as _;
use std::os::fd::{FromRawFd as _, IntoRawFd as _, OwnedFd};

use anyhow::{Context, Result, bail};
use nix::sys::wait::waitpid;
use rustix::fs::{Mode, OFlags};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!("Usage: {} <command> [arg...]", args[0]);
    }

    let (master_fd, slave_name) = pty::pty_master_open().context("pty_master_open")?;
    let master_raw = master_fd.into_raw_fd();

    // SAFETY: single-threaded; no mutexes held across fork.
    let fork_result = unsafe { nix::unistd::fork() }.context("fork")?;

    match fork_result {
        nix::unistd::ForkResult::Child => {
            // SAFETY: master_raw is valid in the child (dup'd across fork).
            unsafe { libc::close(master_raw) };

            // Start a new session so the slave can be the controlling terminal.
            rustix::process::setsid().context("setsid")?;

            // Open slave — O_NOCTTY deferred to TIOCSCTTY below.
            let slave_fd = rustix::fs::open(
                slave_name.as_c_str(),
                OFlags::RDWR | OFlags::NOCTTY,
                Mode::empty(),
            )
            .context("open slave")?;

            rustix::process::ioctl_tiocsctty(&slave_fd).context("tiocsctty")?;

            // Only redirect stdout; stdin/stderr stay on the real terminal.
            rustix::stdio::dup2_stdout(&slave_fd).context("dup2 stdout")?;
            drop(slave_fd);

            // Build argv as null-terminated C strings.
            let cmd_args: Vec<CString> = args[1..]
                .iter()
                .map(|s| CString::new(s.as_str()).unwrap())
                .collect();
            let argv_refs: Vec<&CString> = cmd_args.iter().collect();
            nix::unistd::execvp(&cmd_args[0], &argv_refs).context("execvp")?;
            unreachable!("execvp returned");
        }

        nix::unistd::ForkResult::Parent { child } => {
            // SAFETY: master_raw is a valid, open fd in the parent.
            let master_fd = unsafe { OwnedFd::from_raw_fd(master_raw) };
            let mut buf = [0u8; 256];

            loop {
                let n = match rustix::io::read(&master_fd, &mut buf) {
                    // EIO: slave side closed (child exited); treat as EOF.
                    Ok(0) | Err(rustix::io::Errno::IO) => break,
                    Ok(n) => n,
                    Err(e) => return Err(e).context("read master"),
                };
                std::io::stdout()
                    .write_all(&buf[..n])
                    .context("write stdout")?;
                std::io::stdout().flush()?;
            }

            waitpid(child, None).context("waitpid")?;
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
