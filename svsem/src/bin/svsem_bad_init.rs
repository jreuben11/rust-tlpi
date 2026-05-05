//! TLPI §47.8 — Race-prone `SysV` semaphore initialization (`svsem_bad_init`).
//!
//! Demonstrates the *incorrect* initialization pattern: create with `IPC_CREAT`
//! (not `IPC_EXCL`) and immediately call `semctl(SETVAL)`.  Between the two
//! calls, another process that also uses `IPC_CREAT` (without `IPC_EXCL`) will
//! get the same existing set and may call `SETVAL` simultaneously — a race that
//! can corrupt the semaphore value.  Compare with `svsem_good_init`.
//!
//! Usage: `svsem_bad_init <key>`
use anyhow::{Context, Result};

const SETVAL: libc::c_int = 16;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <key>", args[0]);
    }
    let key: libc::key_t = args[1].parse().context("key")?;

    // SAFETY: semget with IPC_CREAT only — races with any concurrent creator.
    let semid = unsafe { libc::semget(key, 1, libc::IPC_CREAT | 0o600) };
    if semid == -1 {
        return Err(anyhow::anyhow!(
            "semget: {}",
            std::io::Error::last_os_error()
        ));
    }

    println!("Got semaphore {semid}");

    // RACE: another process may have the set at this point and call SETVAL too.
    // SAFETY: SETVAL sets semaphore 0; racy but intentional as demonstration.
    let rc = unsafe { libc::semctl(semid, 0, SETVAL, 1 as libc::c_int) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semctl SETVAL: {}",
            std::io::Error::last_os_error()
        ));
    }
    println!("Semaphore initialized to 1 (racy — use svsem_good_init in production)");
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
    // The racy pattern is intentional; testable only via IPC_PRIVATE
    // which avoids the race.  The binary exists for pedagogical comparison.
    #[test]
    fn test_bad_init_compiles() {
        // Smoke test: just verify the binary is buildable.
    }
}
