use tempfile::NamedTempFile;

#[test]
fn test_t_syslog_runs() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_syslog"))
        .arg("rust-tlpi test message")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Logged to syslog"), "got: {s}");
}

#[test]
fn test_become_daemon_writes_pid() {
    let log = NamedTempFile::new().unwrap();
    let log_path = log.path().to_str().unwrap().to_owned();

    // Spawn the daemon binary; become_daemon double-forks so the child we spawn
    // exits immediately. The grandchild (actual daemon) is orphaned and reparented
    // to init — there is no meaningful handle to wait() on.
    #[allow(clippy::zombie_processes)]
    std::process::Command::new(env!("CARGO_BIN_EXE_become_daemon"))
        .arg(&log_path)
        .spawn()
        .unwrap();

    std::thread::sleep(std::time::Duration::from_millis(500));

    let contents = std::fs::read_to_string(&log_path).unwrap_or_default();
    assert!(
        contents.contains("Daemon PID:"),
        "expected PID in log, got: {contents}"
    );
}
