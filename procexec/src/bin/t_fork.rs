//! TLPI §24.2 — Basic `fork(2)`: parent and child run independently.
use anyhow::Result;
use nix::unistd::{ForkResult, fork};

fn main() -> Result<()> {
    // SAFETY: fork is always safe in a single-threaded process.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            println!("[child] PID={} PPID={}", std::process::id(), unsafe {
                libc::getppid()
            });
        }
        ForkResult::Parent { child } => {
            println!("[parent] PID={} child={child}", std::process::id());
            nix::sys::wait::waitpid(child, None)
                .map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            println!("[parent] child exited");
        }
    }
    Ok(())
}
