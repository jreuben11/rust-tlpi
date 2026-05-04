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

// ── ptmr_sigev_signal ─────────────────────────────────────────────────────────

#[test]
fn test_ptmr_sigev_signal_fires() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ptmr_sigev_signal"))
        .output()
        .unwrap();
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if e.contains("ENOSYS") || e.contains("not supported") {
            return;
        }
        panic!("{e}");
    }
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("expirations"));
}

// ── ptmr_sigev_thread ─────────────────────────────────────────────────────────

#[test]
fn test_ptmr_sigev_thread_fires() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ptmr_sigev_thread"))
        .output()
        .unwrap();
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if e.contains("ENOSYS") || e.contains("not supported") {
            return;
        }
        panic!("{e}");
    }
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("expired"));
}

// ── ptmr_null_evp ─────────────────────────────────────────────────────────────

#[test]
fn test_ptmr_null_evp_expires() {
    // 1s timer — binary should exit within 3s
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ptmr_null_evp"))
        .output()
        .unwrap();
    // Skip if POSIX timers not available
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if e.contains("ENOSYS") || e.contains("not supported") {
            return;
        }
        panic!("{e}");
    }
    assert!(String::from_utf8_lossy(&out.stdout).contains("expired"));
}

// ── cpu_burner ────────────────────────────────────────────────────────────────

#[test]
fn test_cpu_burner_runs() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_cpu_burner"))
        .arg("1") // 1 second only
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Done"));
}

// ── cpu_multi_burner ──────────────────────────────────────────────────────────

#[test]
fn test_cpu_multi_burner_runs() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_cpu_multi_burner"))
        .args(["1", "1"]) // 1 process, 1 second
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("done"));
}

// ── cpu_multithread_burner ────────────────────────────────────────────────────

#[test]
fn test_cpu_multithread_burner_runs() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_cpu_multithread_burner"))
        .args(["1", "1"]) // 1 thread, 1 second
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("done"));
}

// ── timed_read ────────────────────────────────────────────────────────────────

#[test]
fn test_timed_read_timeout() {
    // stdin is /dev/null — should time out immediately with 0-second wait
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_timed_read"))
        .arg("0")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    // 0-second timeout with no input → "Timed out" or exits 0
    assert!(
        out.status.success() || out.status.code() == Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
