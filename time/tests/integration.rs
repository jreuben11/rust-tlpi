// ── curr_time ─────────────────────────────────────────────────────────────────

#[test]
fn test_curr_time_shows_realtime() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_curr_time"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("CLOCK_REALTIME"));
    assert!(s.contains("CLOCK_MONOTONIC"));
}

// ── calendar_time ─────────────────────────────────────────────────────────────

#[test]
fn test_calendar_time_formats_utc_and_local() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_calendar_time"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("UTC:"));
    assert!(s.contains("Local:"));
    assert!(s.contains("mktime"));
}

// ── process_time ──────────────────────────────────────────────────────────────

#[test]
fn test_process_time_shows_cpu_usage() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_process_time"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("User:"));
    assert!(s.contains("System:"));
}

// ── show_time ─────────────────────────────────────────────────────────────────

#[test]
fn test_show_time_default_format() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_show_time"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    // Default format %Y-%m-%d %H:%M:%S %Z; year should be >= 2024
    assert!(
        s.trim().len() >= 19,
        "expected date+time string, got: {s:?}"
    );
}

// ── strtime ───────────────────────────────────────────────────────────────────

#[test]
fn test_strtime_parses_datetime() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_strtime"))
        .args(["2024-03-15 14:30:00", "%Y-%m-%d %H:%M:%S"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("2024"));
    assert!(s.contains("14"));
}
