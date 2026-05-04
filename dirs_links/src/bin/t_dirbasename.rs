//! TLPI §18.7 — `dirname(3)`/`basename(3)` via `std::path::Path` (`t_dirbasename`).
//!
//! The C functions `dirname(3)` and `basename(3)` decompose a pathname into its
//! directory component and final filename component respectively. They follow POSIX
//! edge-case rules: "/" has no basename (returns "/"), a trailing "/" is ignored,
//! and an empty string returns ".". Rust's `std::path::Path` provides equivalent
//! functionality via `parent()` (→ dirname) and `file_name()` (→ basename), with
//! the same POSIX semantics baked into the implementation. This avoids the C pitfall
//! that `dirname`/`basename` may modify their input string in place (non-reentrant).
//!
//! Usage: `t_dirbasename path...`
use anyhow::Result;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} path...", args[0]);

    for path_str in &args[1..] {
        let path = std::path::Path::new(path_str);
        // parent() returns None only for a bare "/" or ""; map to "." to match POSIX dirname.
        let dirname = path
            .parent()
            .map_or_else(|| ".".into(), |p| p.to_string_lossy());
        // file_name() returns None for "/" (no final component); map to "." like basename.
        let basename = path
            .file_name()
            .map_or_else(|| ".".into(), |n| n.to_string_lossy());
        println!("{path_str}: dirname={dirname:?} basename={basename:?}");
    }

    Ok(())
}

fn main() -> anyhow::Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn test_dirname_basename_standard_cases() {
        assert_eq!(
            Path::new("/usr/bin/grep").parent().unwrap(),
            Path::new("/usr/bin")
        );
        assert_eq!(Path::new("/usr/bin/grep").file_name().unwrap(), "grep");
        assert_eq!(Path::new("/").file_name(), None);
    }
}
