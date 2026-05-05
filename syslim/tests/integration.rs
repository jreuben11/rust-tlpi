use std::process::Command;

// ── t_sysconf ─────────────────────────────────────────────────────────────────

#[test]
fn test_t_sysconf_shows_pagesize() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_sysconf"))
        .output()
        .expect("t_sysconf failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("PAGESIZE:"), "stdout: {s}");
    assert!(s.contains("CLK_TCK:"), "stdout: {s}");
}

// ── t_fpathconf ───────────────────────────────────────────────────────────────

#[test]
fn test_t_fpathconf_shows_name_max() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_fpathconf"))
        .arg("/etc/passwd")
        .output()
        .expect("t_fpathconf failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("NAME_MAX:"), "stdout: {s}");
    assert!(s.contains("PATH_MAX:"), "stdout: {s}");
}

#[test]
fn test_t_fpathconf_defaults_to_dot() {
    // No args → uses "." as the path (succeeds on any filesystem).
    let out = Command::new(env!("CARGO_BIN_EXE_t_fpathconf"))
        .output()
        .expect("t_fpathconf failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("NAME_MAX:"), "stdout: {s}");
}
