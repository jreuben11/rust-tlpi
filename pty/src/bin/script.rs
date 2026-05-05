//! TLPI §64.6 — Record a terminal session to file (like `script(1)`) `[B]`.
//!
//! Forks a child shell whose stdio is connected to a pty slave.  The parent
//! multiplexes between the calling terminal and the pty master using
//! `select(2)`: keystrokes typed by the user are forwarded to the child shell,
//! and everything the shell writes is both displayed on the calling terminal
//! and appended to a log file.  The parent's terminal is put into raw mode so
//! that characters are delivered one at a time without line-editing.
//!
//! Usage: `script [file]`   (default log file: `typescript`)
use std::ffi::CString;
use std::io::Write as _;
use std::os::fd::{AsRawFd as _, RawFd};

use anyhow::{Context, Result};
use nix::sys::wait::waitpid;
use pty::ForkChild;
use rustix::termios::{OptionalActions, Termios, tcgetattr, tcsetattr};

/// Multiplex with `select(2)`: block until one of the fds is readable.
/// Returns `(stdin_ready, master_ready)`.
unsafe fn select_read(stdin_fd: RawFd, master_fd: RawFd) -> std::io::Result<(bool, bool)> {
    let mut rfds: libc::fd_set = unsafe { std::mem::zeroed() };
    unsafe {
        libc::FD_ZERO(&raw mut rfds);
        libc::FD_SET(stdin_fd, &raw mut rfds);
        libc::FD_SET(master_fd, &raw mut rfds);
    }
    let nfds = stdin_fd.max(master_fd) + 1;
    // select(2) blocks until one fd becomes readable; NULL timeout = infinite wait.
    let ret = unsafe {
        libc::select(
            nfds,
            &raw mut rfds,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ret < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let stdin_ready = unsafe { libc::FD_ISSET(stdin_fd, &raw const rfds) };
    let master_ready = unsafe { libc::FD_ISSET(master_fd, &raw const rfds) };
    Ok((stdin_ready, master_ready))
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let log_path = if args.len() > 1 {
        args[1].as_str()
    } else {
        "typescript"
    };
    let mut log_file =
        std::fs::File::create(log_path).with_context(|| format!("create {log_path}"))?;

    // Save and set raw mode on the calling terminal so keystrokes pass through.
    let tty_stdin = rustix::stdio::stdin();
    let orig: Termios = tcgetattr(tty_stdin).context("tcgetattr")?;
    let mut raw = orig.clone();
    raw.make_raw();
    tcsetattr(tty_stdin, OptionalActions::Flush, &raw).context("tcsetattr raw")?;

    let result = script_loop(&mut log_file);

    // Always restore terminal before returning.
    let _ = tcsetattr(tty_stdin, OptionalActions::Flush, &orig);
    result
}

fn script_loop(log_file: &mut std::fs::File) -> Result<()> {
    match pty::pty_fork().context("pty_fork")? {
        ForkChild::Child => {
            // Child: exec $SHELL; stdio already connected to pty slave.
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned());
            let shell_cstr = CString::new(shell).context("CString")?;
            nix::unistd::execv(&shell_cstr, &[&shell_cstr]).context("execv")?;
            unreachable!("execv returned");
        }

        ForkChild::Parent {
            master_fd,
            child_pid,
            ..
        } => {
            let master_raw = master_fd.as_raw_fd();
            // stdin fd 0 is the calling terminal (already in raw mode).
            let stdin_raw: RawFd = 0;
            let mut buf = [0u8; 256];

            loop {
                // SAFETY: fds are valid for the duration of this loop.
                let (stdin_ready, master_ready) =
                    unsafe { select_read(stdin_raw, master_raw) }.context("select")?;

                if stdin_ready {
                    // Forward user keystrokes to the shell.
                    let n =
                        rustix::io::read(rustix::stdio::stdin(), &mut buf).context("read stdin")?;
                    if n == 0 {
                        break;
                    }
                    rustix::io::write(&master_fd, &buf[..n]).context("write master")?;
                }

                if master_ready {
                    let n = match rustix::io::read(&master_fd, &mut buf) {
                        // EIO: all slave fds closed (child exited); treat as EOF.
                        Ok(0) | Err(rustix::io::Errno::IO) => break,
                        Ok(n) => n,
                        Err(e) => return Err(e).context("read master"),
                    };
                    // Write to calling terminal.
                    std::io::stdout()
                        .write_all(&buf[..n])
                        .context("write stdout")?;
                    std::io::stdout().flush()?;
                    // Append to log file.
                    log_file.write_all(&buf[..n]).context("write log")?;
                }
            }

            waitpid(child_pid, None).context("waitpid")?;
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
