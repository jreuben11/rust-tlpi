use std::process::Command;

fn parse_semid(stdout: &str) -> Option<i32> {
    stdout
        .lines()
        .find_map(|l| l.trim().parse::<i32>().ok())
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
        .args(["-cp", "1"])
        .output()
        .expect("svsem_create");
    assert!(
        out.status.success(),
        "create: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let semid = parse_semid(&String::from_utf8_lossy(&out.stdout))
        .expect("could not parse semid");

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
