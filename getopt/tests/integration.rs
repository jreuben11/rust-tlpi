use std::process::Command;

// ── t_getopt ──────────────────────────────────────────────────────────────────

#[test]
fn test_t_getopt_no_args_succeeds() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_getopt"))
        .output()
        .expect("t_getopt failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn test_t_getopt_with_num_opt() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_getopt"))
        .args(["-n", "42"])
        .output()
        .expect("t_getopt failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("42"), "stdout: {s}");
}

#[test]
fn test_t_getopt_with_str_and_print_opts() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_getopt"))
        .args(["-s", "hello", "-p", "extra"])
        .output()
        .expect("t_getopt failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("hello"), "stdout: {s}");
    assert!(s.contains("true"), "stdout: {s}");
    assert!(s.contains("extra"), "stdout: {s}");
}
