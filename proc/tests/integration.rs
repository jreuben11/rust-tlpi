// ── display_env ───────────────────────────────────────────────────────────────

#[test]
fn test_display_env_shows_path() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_display_env"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .any(|l| l.starts_with("PATH="))
    );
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
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("text"));
    assert!(s.contains("heap"));
    assert!(s.contains("stack"));
}

// ── setenv ────────────────────────────────────────────────────────────────────

#[test]
fn test_setenv_overwrite_remove() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_setenv"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("first"));
    assert!(s.contains("overwrite"));
    assert!(s.contains("None"));
}

// ── longjmp ───────────────────────────────────────────────────────────────────

#[test]
fn test_longjmp_catch_unwind() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_longjmp"))
        .args(["3"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Caught panic"));
    assert!(s.contains("Continuing after catch_unwind"));
}

// ── bad_longjmp ───────────────────────────────────────────────────────────────

#[test]
fn test_bad_longjmp_safe_in_rust() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_bad_longjmp"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Stack frames were valid"));
}

// ── setjmp_vars ───────────────────────────────────────────────────────────────

#[test]
fn test_setjmp_vars_no_clobbering() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_setjmp_vars"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("No clobbering"));
}
