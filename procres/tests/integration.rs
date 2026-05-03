//! Integration tests for procres binaries.

#[test]
fn test_print_rlimit_runs() {
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_print_rlimit"))
        .status()
        .expect("spawn print_rlimit");
    assert!(status.success());
}

#[test]
fn test_print_rusage_runs() {
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_print_rusage"))
        .status()
        .expect("spawn print_rusage");
    assert!(status.success());
}

#[test]
fn test_rusage_measures_child() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rusage"))
        .args(["true"])
        .output()
        .expect("spawn rusage");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("CPU time"));
}

#[test]
#[ignore = "forks and burns 3 s of CPU; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_rusage_wait_shows_usage_after_wait() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 to run this test"
    );

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rusage_wait"))
        .output()
        .expect("spawn rusage_wait");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Before wait:"));
    assert!(stdout.contains("After wait:"));
}

#[test]
#[ignore = "modifies RLIMIT_NPROC; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_rlimit_nproc_hits_limit() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 to run this test"
    );

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rlimit_nproc"))
        .args(["5"])
        .output()
        .expect("spawn rlimit_nproc");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Child 1"));
}
