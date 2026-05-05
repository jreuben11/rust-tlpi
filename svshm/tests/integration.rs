use std::process::Command;

fn parse_shmid(stdout: &str) -> Option<i32> {
    stdout
        .lines()
        .find_map(|l| l.trim().parse::<i32>().ok())
}

// ── svshm lifecycle ───────────────────────────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svshm_create_rm() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    // Create a private shared memory segment of 4096 bytes.
    let out = Command::new(env!("CARGO_BIN_EXE_svshm_create"))
        .args(["-cp", "4096"])
        .output()
        .expect("svshm_create");
    assert!(
        out.status.success(),
        "create: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let shmid = parse_shmid(&String::from_utf8_lossy(&out.stdout))
        .expect("could not parse shmid");

    // Remove the segment.
    let out = Command::new(env!("CARGO_BIN_EXE_svshm_rm"))
        .arg(shmid.to_string())
        .output()
        .expect("svshm_rm");
    assert!(
        out.status.success(),
        "rm: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
