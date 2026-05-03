// ── display_env ───────────────────────────────────────────────────────────────

#[test]
fn test_display_env_shows_path() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_display_env"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.lines().any(|l| l.starts_with("PATH=")));
}

// ── necho ─────────────────────────────────────────────────────────────────────

#[test]
fn test_necho_no_trailing_newline() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_necho"))
        .args(["hello", "world"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"hello world");
}

// ── mem_segments ──────────────────────────────────────────────────────────────

#[test]
fn test_mem_segments_prints_addresses() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mem_segments"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("text"));
    assert!(s.contains("heap"));
    assert!(s.contains("stack"));
}
