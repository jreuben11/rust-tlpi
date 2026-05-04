//! TLPI §15.3 — `chown(2)` / `lchown(2)`: changing file ownership.
//!
//! `chown(2)` changes the owner (UID) and group (GID) of a file. Passing `None`
//! for either leaves that field unchanged — the Rust `rustix` API mirrors the C
//! convention of passing -1 to mean "don't change".
//!
//! Privilege rules (Linux):
//!   - Only a privileged process (`CAP_CHOWN`) can change the owner to an arbitrary UID.
//!   - An unprivileged process can change the group to any supplementary group it belongs to.
//!   - Changing ownership clears the SUID/SGID bits as a security measure.
//!
//! `lchown(2)` operates on the symlink itself rather than its target — important
//! for symlinks that should have a different owner than the file they point to.
//! `rustix::fs::chown` uses `AT_SYMLINK_NOFOLLOW` when given a `None` fd, which
//! mirrors `lchown` semantics; the `chown` name here follows the path.
//!
//! Key syscalls: `chown(2)`, `stat(2)`.
//! Usage: `t_chown file uid|skip gid|skip`
use anyhow::{Context, Result};
use rustix::fs::{Gid, Uid, chown, stat};

fn parse_id<T, F>(s: &str, label: &str, wrap: F) -> Result<Option<T>>
where
    F: Fn(u32) -> T,
{
    if s == "skip" {
        Ok(None)
    } else {
        let v: u32 = s
            .parse()
            .with_context(|| format!("{label} must be a uint or 'skip'"))?;
        Ok(Some(wrap(v)))
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 4, "Usage: {} file uid|skip gid|skip", args[0]);

    let path = &args[1];
    // `None` for owner or group tells `chown(2)` to leave that field unchanged
    // (internally passed to the kernel as -1 cast to uid_t/gid_t).
    let owner = parse_id(&args[2], "uid", Uid::from_raw)?;
    let group = parse_id(&args[3], "gid", Gid::from_raw)?;

    chown(path, owner, group).with_context(|| format!("chown({path})"))?;

    // Re-stat to confirm the change; `st_uid`/`st_gid` reflect the new values.
    let st = stat(path).with_context(|| format!("stat({path})"))?;
    println!("uid={} gid={}", st.st_uid, st.st_gid);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
