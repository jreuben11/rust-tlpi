use tempfile::tempdir;

// ── list_files ────────────────────────────────────────────────────────────────

#[test]
fn test_list_files_shows_entries() {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("alpha.txt"), b"").unwrap();
    std::fs::write(dir.path().join("beta.txt"), b"").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_list_files"))
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("alpha.txt"));
    assert!(s.contains("beta.txt"));
}

// ── view_symlink ──────────────────────────────────────────────────────────────

#[test]
fn test_view_symlink_shows_target() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("target.txt");
    std::fs::write(&target, b"x").unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_view_symlink"))
        .arg(link.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("->"));
}

// ── bad_symlink ───────────────────────────────────────────────────────────────

#[test]
fn test_bad_symlink_dangling() {
    let dir = tempdir().unwrap();
    let link = dir.path().join("dangling");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_bad_symlink"))
        .args([link.to_str().unwrap(), "/nonexistent/path/xyz"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("dangling"));
    assert!(s.contains("lstat") && s.contains("succeeded"));
}

// ── t_unlink ──────────────────────────────────────────────────────────────────

#[test]
fn test_t_unlink_hard_links() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("source");
    let lnk = dir.path().join("hardlink");
    std::fs::write(&src, b"data").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_unlink"))
        .args([src.to_str().unwrap(), lnk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("nlink=2"));
    assert!(s.contains("nlink=1"));
}

// ── t_dirbasename ─────────────────────────────────────────────────────────────

#[test]
fn test_t_dirbasename_standard_paths() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_dirbasename"))
        .args(["/usr/bin/grep", "/etc/passwd"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("\"grep\""));
    assert!(s.contains("\"passwd\""));
}

// ── nftw_dir_tree ─────────────────────────────────────────────────────────────

#[test]
fn test_nftw_dir_tree_walks_recursively() {
    let dir = tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/file.txt"), b"").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_nftw_dir_tree"))
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("sub"));
    assert!(s.contains("file.txt"));
}

// ── file_type_stats ───────────────────────────────────────────────────────────

#[test]
fn test_file_type_stats_counts() {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), b"").unwrap();
    std::fs::write(dir.path().join("b.txt"), b"").unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_file_type_stats"))
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Regular:      2"));
    assert!(s.contains("Directories:  2")); // root + sub
}
