//! Integration tests for procpri binaries.

#[test]
fn test_t_setpriority_self_process() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_t_setpriority"))
        .args(["p", "0", "0"])
        .output()
        .expect("spawn t_setpriority");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Nice value"));
}

#[test]
fn test_t_setpriority_self_pgrp() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_t_setpriority"))
        .args(["g", "0", "0"])
        .output()
        .expect("spawn t_setpriority");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Nice value"));
}

#[test]
fn test_sched_view_self() {
    let pid = std::process::id().to_string();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_sched_view"))
        .args([&pid])
        .output()
        .expect("spawn sched_view");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("OTHER") || stdout.contains("BATCH") || stdout.contains("IDLE"));
}

#[test]
fn test_sched_set_other_self() {
    // Setting SCHED_OTHER priority 0 on the calling process requires no privilege.
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_sched_set"))
        .args(["o", "0"])
        .status()
        .expect("spawn sched_set");
    assert!(status.success());
}

#[test]
fn test_t_sched_getaffinity_self() {
    let pid = std::process::id().to_string();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_t_sched_getaffinity"))
        .args([&pid])
        .output()
        .expect("spawn t_sched_getaffinity");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("CPUs:"));
}

#[test]
fn test_t_sched_setaffinity_self() {
    // Allow all CPUs by setting the full mask; this is a no-op on most systems.
    let pid = std::process::id().to_string();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_t_sched_setaffinity"))
        .args([&pid, "0xffffffffffffffff"])
        .status()
        .expect("spawn t_sched_setaffinity");
    assert!(status.success());
}
