use std::process::Command;

// ── ttyname ───────────────────────────────────────────────────────────────────

#[test]
fn test_ttyname_runs_without_terminal() {
    // In a non-interactive test harness, stdin/stdout/stderr are not terminals.
    // The binary should still exit 0 and report "(not a terminal)" for each fd.
    let out = Command::new(env!("CARGO_BIN_EXE_ttyname"))
        .output()
        .expect("ttyname failed");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("not a terminal") || s.contains("->"),
        "stdout: {s}"
    );
}
