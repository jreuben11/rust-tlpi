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

#[cfg(test)]
mod tests {
    use rustix::fs::{Gid, Uid};

    use super::parse_id;

    #[test]
    fn test_parse_id_skip_uid() {
        let result: Option<Uid> = parse_id("skip", "uid", Uid::from_raw).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_id_skip_gid() {
        let result: Option<Gid> = parse_id("skip", "gid", Gid::from_raw).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_id_numeric_uid() {
        let result: Option<Uid> = parse_id("1000", "uid", Uid::from_raw).unwrap();
        assert!(result.is_some());
        assert_eq!(result.unwrap().as_raw(), 1000);
    }

    #[test]
    fn test_parse_id_zero() {
        let result: Option<Uid> = parse_id("0", "uid", Uid::from_raw).unwrap();
        assert_eq!(result.unwrap().as_raw(), 0);
    }

    #[test]
    fn test_parse_id_invalid_returns_error() {
        let result: Result<Option<Uid>, _> = parse_id("not_a_number", "uid", Uid::from_raw);
        assert!(result.is_err());
    }

    #[test]
    fn test_chown_to_current_user() {
        // Changing a file's owner to the current UID/GID should always succeed
        // for the file's own owner, without needing CAP_CHOWN.
        use rustix::fs::{chown, stat};
        use rustix::process::{getgid, getuid};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test_chown");
        std::fs::write(&path, b"").unwrap();

        let uid = getuid();
        let gid = getgid();
        chown(&path, Some(uid), Some(gid)).unwrap();

        let st = stat(&path).unwrap();
        assert_eq!(st.st_uid, uid.as_raw());
        assert_eq!(st.st_gid, gid.as_raw());
    }

    #[test]
    fn test_chown_to_arbitrary_uid_requires_cap() {
        use caps::{CapSet, Capability};
        use rustix::fs::chown;

        let has_cap =
            caps::has_cap(None, CapSet::Effective, Capability::CAP_CHOWN).unwrap_or(false);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test_chown_arb");
        std::fs::write(&path, b"").unwrap();

        // Use a UID that is almost certainly different from the current user.
        let target_uid = rustix::fs::Uid::from_raw(65534); // nobody

        if has_cap {
            chown(&path, Some(target_uid), None).unwrap();
            let st = rustix::fs::stat(&path).unwrap();
            assert_eq!(st.st_uid, 65534);
        } else {
            let result = chown(&path, Some(target_uid), None);
            assert!(result.is_err(), "expected EPERM without CAP_CHOWN");
        }
    }
}
