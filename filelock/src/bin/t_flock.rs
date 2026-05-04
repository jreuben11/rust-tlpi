//! TLPI §55.2 — `flock(2)` advisory whole-file locking.
//!
//! `flock(2)` provides a simple whole-file advisory locking mechanism. Unlike POSIX
//! record locks (`fcntl F_SETLK`), `flock` locks are associated with the *open file
//! description* (not the process), so they are inherited across `fork` and persist
//! until all fds referring to the same description are closed.
//!
//! Two important quirks:
//!   1. `flock` does not lock NFS files — it is local-kernel only.
//!   2. A process can upgrade a shared lock to exclusive (or vice versa) atomically
//!      if `LOCK_NB` is not set; the upgrade blocks until all conflicting locks clear.
//!
//! `nix::fcntl::Flock` is a safe RAII wrapper: the lock is released automatically
//! when the `Flock` guard is dropped (i.e. when the fd it wraps is closed).
//!
//! Key syscalls: `flock(2)`, `open(2)`.
//! Usage: `t_flock file {s|x|u} [nb]`
use anyhow::{Context, Result};
use nix::fcntl::{Flock, FlockArg};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 3 || args.len() == 4,
        "Usage: {} file {{s|x|u}} [nb]",
        args[0]
    );

    let path = &args[1];
    let lock_type = args[2].as_str();
    let nonblocking = args.get(3).is_some_and(|s| s == "nb");

    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .with_context(|| format!("opening {path}"))?;

    // `LOCK_SH` (shared/read) allows multiple processes to hold it simultaneously.
    // `LOCK_EX` (exclusive/write) requires all other locks to be released first.
    // The `Nonblock` variants return `EWOULDBLOCK` immediately rather than sleeping.
    let arg = match (lock_type, nonblocking) {
        ("s", false) => FlockArg::LockShared,
        ("s", true) => FlockArg::LockSharedNonblock,
        ("x", false) => FlockArg::LockExclusive,
        ("x", true) => FlockArg::LockExclusiveNonblock,
        ("u", _) => FlockArg::Unlock,
        _ => anyhow::bail!("unknown lock type {lock_type:?}; use s, x, or u"),
    };

    // `Flock::lock` acquires the lock and wraps the file in a RAII guard; calling
    // `.unlock()` or dropping `_lock` releases the lock via a closing `flock(LOCK_UN)`.
    let _lock = Flock::lock(file, arg).map_err(|(_, e)| anyhow::anyhow!("flock: {e}"))?;

    let label = match lock_type {
        "s" => "shared",
        "x" => "exclusive",
        _ => "unlock",
    };
    println!(
        "PID {} acquired {label} lock on {path:?} — press Enter to release",
        std::process::id()
    );
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok();

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
