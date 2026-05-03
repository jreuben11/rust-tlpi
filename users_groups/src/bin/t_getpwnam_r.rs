//! TLPI §8.4 — Thread-safe `getpwnam_r(3)` via `nix::unistd::User::from_name`.
//!
//! Usage: `t_getpwnam_r username`
use anyhow::Result;
use nix::unistd::User;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} username", args[0]);

    match User::from_name(&args[1]).map_err(|e| anyhow::anyhow!("getpwnam_r: {e}"))? {
        None => println!("User '{}' not found", args[1]),
        Some(u) => println!(
            "name={}  uid={}  gid={}  dir={}  shell={}",
            u.name,
            u.uid,
            u.gid,
            u.dir.display(),
            u.shell.display(),
        ),
    }
    Ok(())
}
