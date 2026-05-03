// ── t_nanosleep ───────────────────────────────────────────────────────────────

#[test]
fn test_t_nanosleep_zero_duration() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_nanosleep"))
        .args(["0", "0"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Slept"));
}

// ── t_clock_nanosleep ─────────────────────────────────────────────────────────

#[test]
fn test_t_clock_nanosleep_relative() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_clock_nanosleep"))
        .args(["0", "0"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("elapsed"));
}

// ── demo_timerfd ──────────────────────────────────────────────────────────────

#[test]
fn test_demo_timerfd_fires() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_demo_timerfd"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Timer fired"));
    assert!(s.contains("Periodic expiration 3"));
}

// ── real_timer ────────────────────────────────────────────────────────────────

#[test]
fn test_real_timer_receives_signals() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_real_timer"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("SIGALRM"));
}
