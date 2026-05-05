//! TLPI §63.7 — Landlock v2 `LANDLOCK_ACCESS_FS_REFER` (cross-directory rename) `[A]`.
//!
//! `LANDLOCK_ACCESS_FS_REFER` (Landlock ABI v2, Linux 5.19) controls whether a process
//! can rename or link files across directory boundaries.  Without a `REFER` grant on the
//! destination directory, cross-directory `rename(2)` fails.
//!
//! This example builds a v2 ruleset, grants `REFER` (and the rest of `from_all(V2)`) on
//! `/tmp` only, then applies it.  After restriction:
//! - A rename *within* `/tmp` succeeds (same directory, no cross-dir move).
//! - A rename *from* `/tmp` to a path outside the ruleset fails (EACCES or EXDEV):
//!   EACCES because the destination directory is not in the ruleset at all, or EXDEV
//!   because the REFER right is not granted on both endpoints.
//!
//! `[A]` — applies `restrict_self()`, permanently altering the calling process.
//!
//! Usage: `landlock_refer`
use std::fs;

use anyhow::{Context, Result};
use landlock::{
    ABI, Access, AccessFs, PathBeneath, PathFd, Ruleset, RulesetAttr, RulesetCreatedAttr,
    RulesetStatus,
};
use tempfile::TempDir;

fn run() -> Result<()> {
    // V2 includes LANDLOCK_ACCESS_FS_REFER in from_all().
    let abi = ABI::V2;

    // Create two temp dirs: one inside /tmp (in the ruleset), one under /tmp as well
    // but we'll attempt rename into a sub-subdir that's not separately granted.
    let tmp_dir = TempDir::new().context("create temp dir")?;
    let src_file = tmp_dir.path().join("src_file.txt");
    let dst_same_dir = tmp_dir.path().join("dst_same_dir.txt");

    // Create a second temp dir; both are under /tmp so both fall under the ruleset.
    let tmp_dir2 = TempDir::new().context("create second temp dir")?;
    let dst_other_dir = tmp_dir2.path().join("dst_other_dir.txt");

    // Write the source file before applying the landlock restriction.
    fs::write(&src_file, b"hello").context("write src_file")?;

    let status = Ruleset::default()
        .handle_access(AccessFs::from_all(abi))
        .context("handle_access")?
        .create()
        .context("create ruleset")?
        // Grant all v2 access rights (including REFER) on /tmp.
        // This covers cross-directory renames *within* the /tmp subtree.
        .add_rule(PathBeneath::new(
            PathFd::new("/tmp").context("open /tmp")?,
            AccessFs::from_all(abi),
        ))
        .context("add /tmp rule")?
        // Allow read-only access to /usr to keep the dynamic linker functional.
        .add_rule(PathBeneath::new(
            PathFd::new("/usr").context("open /usr")?,
            AccessFs::from_read(abi),
        ))
        .context("add /usr rule")?
        .restrict_self()
        .context("restrict_self")?;

    match status.ruleset {
        RulesetStatus::FullyEnforced => println!("Landlock v2: fully enforced"),
        RulesetStatus::PartiallyEnforced => {
            println!("Landlock v2: partially enforced (kernel ABI < v2 — REFER not active)");
        }
        RulesetStatus::NotEnforced => {
            println!("Landlock v2: NOT enforced (kernel too old or Landlock disabled)");
        }
    }

    // Same-directory rename within /tmp: should succeed (no cross-dir involved).
    match fs::rename(&src_file, &dst_same_dir) {
        Ok(()) => println!("rename within /tmp succeeded — as expected"),
        Err(e) => println!("rename within /tmp failed unexpectedly: {e}"),
    }

    // Cross-directory rename within /tmp subtree: both dirs are under /tmp so REFER
    // is granted on both endpoints.  This should succeed.
    match fs::rename(&dst_same_dir, &dst_other_dir) {
        Ok(()) => {
            println!(
                "cross-dir rename within /tmp subtree succeeded — REFER grants cross-dir move"
            );
        }
        Err(e) => {
            // EXDEV: REFER not granted on both endpoints (older kernel mapping or v1 enforcement).
            // EACCES: destination dir not in ruleset at all.
            println!(
                "cross-dir rename failed: {e} (errno {})",
                e.raw_os_error().unwrap_or(-1)
            );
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

#[cfg(test)]
mod tests {
    use landlock::{ABI, Access, AccessFs, Ruleset, RulesetAttr};

    #[test]
    fn test_abi_v2_is_available() {
        // ABI::V2 must exist as a variant; from_all(V2) must include Refer.
        let abi = ABI::V2;
        let all_v2 = AccessFs::from_all(abi);
        let all_v1 = AccessFs::from_all(ABI::V1);
        // V2 strictly extends V1 with AccessFs::Refer.
        assert!(all_v2 != all_v1, "V2 should have more rights than V1");
        assert!(
            all_v2.contains(AccessFs::Refer),
            "V2 should include AccessFs::Refer"
        );
    }

    #[test]
    fn test_path_fd_new_nonexistent_returns_error() {
        use landlock::PathFd;
        let result = PathFd::new("/nonexistent/path/that/does/not/exist");
        assert!(
            result.is_err(),
            "PathFd::new on nonexistent path should fail"
        );
    }

    #[test]
    fn test_ruleset_creation_without_restrict_self() {
        // Build and partially configure a ruleset without calling restrict_self().
        // This is safe to run under llvm-cov since process state is not mutated.
        let abi = ABI::V2;
        let result = Ruleset::default().handle_access(AccessFs::from_all(abi));
        assert!(result.is_ok(), "ruleset handle_access V2: {result:?}");
    }
}
