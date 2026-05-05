use std::process::Command;

// ── t_uname ───────────────────────────────────────────────────────────────────

#[test]
fn test_t_uname_shows_linux() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_uname"))
        .output()
        .expect("t_uname failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("sysname:"), "stdout: {s}");
    assert!(s.contains("Linux"), "stdout: {s}");
    assert!(s.contains("machine:"), "stdout: {s}");
}

// ── procfs_user_exe ───────────────────────────────────────────────────────────

#[test]
fn test_procfs_user_exe_self() {
    let pid = std::process::id();
    let out = Command::new(env!("CARGO_BIN_EXE_procfs_user_exe"))
        .arg(pid.to_string())
        .output()
        .expect("procfs_user_exe failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("exe ->"), "stdout: {s}");
}

#[test]
fn test_procfs_user_exe_no_args_reads_own_pid() {
    let out = Command::new(env!("CARGO_BIN_EXE_procfs_user_exe"))
        .output()
        .expect("procfs_user_exe failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("exe ->"), "stdout: {s}");
}

// ── procfs_pidmax ─────────────────────────────────────────────────────────────

#[test]
fn test_procfs_pidmax_prints_value() {
    let out = Command::new(env!("CARGO_BIN_EXE_procfs_pidmax"))
        .output()
        .expect("procfs_pidmax failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("pid_max ="), "stdout: {s}");
}
