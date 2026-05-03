//! Integration tests for progconc binaries.

#[test]
fn test_syscall_speed_runs_to_completion() {
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_syscall_speed"))
        .args(["1000"])
        .status()
        .expect("spawn syscall_speed");
    assert!(status.success());
}
