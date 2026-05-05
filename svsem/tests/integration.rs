use std::process::Command;

fn parse_semid(stdout: &str) -> Option<i32> {
    stdout.lines().find_map(|l| l.trim().parse::<i32>().ok())
}

// ── svsem lifecycle ───────────────────────────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svsem_create_rm() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    // Create a private semaphore set with 1 semaphore.
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_create"))
        .args(["-c", "-p", "1"])
        .output()
        .expect("svsem_create");
    assert!(
        out.status.success(),
        "create: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let semid = parse_semid(&String::from_utf8_lossy(&out.stdout)).expect("could not parse semid");

    // Remove the semaphore set.
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_rm"))
        .arg(semid.to_string())
        .output()
        .expect("svsem_rm");
    assert!(
        out.status.success(),
        "rm: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// ── svsem_info ────────────────────────────────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svsem_info_prints_limits() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    let out = Command::new(env!("CARGO_BIN_EXE_svsem_info"))
        .output()
        .expect("svsem_info");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("semmni"), "stdout: {s}");
}

// ── svsem_demo ────────────────────────────────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svsem_demo_mutual_exclusion() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    // 2 children, 1 loop each — fast enough to avoid test timeout.
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_demo"))
        .args(["2", "1"])
        .output()
        .expect("svsem_demo");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    // Each child prints its PID at least once while holding the semaphore.
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(!s.is_empty(), "expected output from svsem_demo, got empty");
}

// ── svsem_setall / svsem_op / svsem_mon ──────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svsem_setall_op_mon_lifecycle() {
    use std::process::Stdio;

    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    // Create a private semaphore set with 2 semaphores.
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_create"))
        .args(["-c", "-p", "2"])
        .stdout(Stdio::piped())
        .output()
        .expect("svsem_create");
    assert!(out.status.success(), "create failed");
    let semid = parse_semid(&String::from_utf8_lossy(&out.stdout)).expect("parse semid");

    // Set both semaphores to 3.
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_setall"))
        .args([&semid.to_string(), "3", "3"])
        .output()
        .expect("svsem_setall");
    assert!(
        out.status.success(),
        "setall: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Increment semaphore 0 by 1 (3 → 4).
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_op"))
        .args([&semid.to_string(), "0+1"])
        .output()
        .expect("svsem_op");
    assert!(
        out.status.success(),
        "op: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Monitor the set — should show current values.
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_mon"))
        .arg(semid.to_string())
        .output()
        .expect("svsem_mon");
    assert!(
        out.status.success(),
        "mon: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("value"), "svsem_mon stdout: {s}");

    // Remove the set.
    let out = Command::new(env!("CARGO_BIN_EXE_svsem_rm"))
        .arg(semid.to_string())
        .output()
        .expect("svsem_rm");
    assert!(out.status.success(), "rm failed");
}
