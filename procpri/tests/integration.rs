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

// ── demo_sched_fifo ───────────────────────────────────────────────────────────

#[test]
#[ignore = "requires CAP_SYS_NICE; run with TLPI_ALLOW_DESTRUCTIVE=1 in a privileged container"]
fn test_demo_sched_fifo_runs_and_produces_output() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 and run with CAP_SYS_NICE"
    );

    // demo_sched_fifo forks a child; both run ~3 CPU seconds then exit.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_demo_sched_fifo"))
        .output()
        .expect("demo_sched_fifo");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    // Both parent and child print periodic cpu= status lines.
    assert!(s.contains("cpu="), "expected cpu= lines, stdout: {s}");
}
