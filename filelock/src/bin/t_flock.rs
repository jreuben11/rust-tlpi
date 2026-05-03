/// TLPI §55.2 — `flock(2)` advisory locking.
///
/// Usage: `t_flock` file {s|x|u} [nb]
///   s = shared lock, x = exclusive lock, u = unlock (releases any existing lock)
///   nb = non-blocking (fails immediately if lock cannot be acquired)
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

    let arg = match (lock_type, nonblocking) {
        ("s", false) => FlockArg::LockShared,
        ("s", true) => FlockArg::LockSharedNonblock,
        ("x", false) => FlockArg::LockExclusive,
        ("x", true) => FlockArg::LockExclusiveNonblock,
        ("u", _) => FlockArg::Unlock,
        _ => anyhow::bail!("unknown lock type {lock_type:?}; use s, x, or u"),
    };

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
