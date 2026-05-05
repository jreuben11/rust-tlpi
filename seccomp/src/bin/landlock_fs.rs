//! TLPI §63.7 — Landlock v1 filesystem restrictions `[A]`.
//!
//! Landlock (Linux 5.13+) is an unprivileged security sandbox — a process can
//! restrict its own filesystem access using a ruleset without any capabilities.
//! Landlock rules are immutable once applied and are inherited by child processes.
//!
//! The three-step pattern:
//!   1. `Ruleset::from_set()` — create a new ruleset declaring which access
//!      rights it controls.
//!   2. `ruleset.add_rule(...)` — grant specific access on a specific path.
//!   3. `ruleset.restrict_self()` — apply; from this point the process is
//!      confined to the declared rules.
//!
//! After restriction, any access not explicitly granted is denied with `EACCES`.
//!
//! Usage: `landlock_fs`
use anyhow::{Context, Result};
use landlock::{
    ABI, Access, AccessFs, PathBeneath, PathFd, Ruleset, RulesetAttr, RulesetCreatedAttr,
    RulesetStatus,
};

fn run() -> Result<()> {
    let abi = ABI::V1;

    // Build a ruleset that controls all filesystem access rights in ABI v1.
    let status = Ruleset::default()
        .handle_access(AccessFs::from_all(abi))
        .context("handle_access")?
        .create()
        .context("create ruleset")?
        // Allow read-only access to /usr (to keep dynamic linker working).
        .add_rule(PathBeneath::new(
            PathFd::new("/usr").context("open /usr")?,
            AccessFs::from_read(abi),
        ))
        .context("add /usr rule")?
        // Allow read+write to /tmp.
        .add_rule(PathBeneath::new(
            PathFd::new("/tmp").context("open /tmp")?,
            AccessFs::from_all(abi),
        ))
        .context("add /tmp rule")?
        .restrict_self()
        .context("restrict_self")?;

    match status.ruleset {
        RulesetStatus::FullyEnforced => println!("Landlock: fully enforced"),
        RulesetStatus::PartiallyEnforced => println!("Landlock: partially enforced (older kernel)"),
        RulesetStatus::NotEnforced => {
            println!("Landlock: NOT enforced (kernel too old or disabled)");
        }
    }

    // /usr should be readable.
    match std::fs::read_dir("/usr") {
        Ok(_) => println!("read_dir(\"/usr\") OK — allowed"),
        Err(e) => println!("read_dir(\"/usr\") failed: {e}"),
    }

    // /etc should be blocked (not in the ruleset).
    match std::fs::read_dir("/etc") {
        Err(e) if e.raw_os_error() == Some(libc::EACCES) => {
            println!("read_dir(\"/etc\") blocked by Landlock (EACCES) — as expected");
        }
        Err(e) => println!("read_dir(\"/etc\") failed with: {e}"),
        Ok(_) => println!("read_dir(\"/etc\") succeeded (Landlock not enforced)"),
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
    fn test_ruleset_creation() {
        let abi = ABI::V1;
        let result = Ruleset::default().handle_access(AccessFs::from_all(abi));
        assert!(result.is_ok(), "ruleset handle_access: {result:?}");
    }

    #[test]
    fn test_access_fs_from_read() {
        // Ensure from_read() returns a subset of from_all().
        let abi = ABI::V1;
        let read_set = AccessFs::from_read(abi);
        let all_set = AccessFs::from_all(abi);
        // from_read is a subset of from_all — check intersection equals from_read.
        assert_eq!(read_set & all_set, read_set);
    }
}
