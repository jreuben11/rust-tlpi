use std::process::Command;

// Helper: parse the msqid printed by svmsg_create.
fn parse_msqid(stdout: &str) -> Option<i32> {
    stdout
        .lines()
        .find_map(|l| l.trim().parse::<i32>().ok())
}

// ── svmsg lifecycle ───────────────────────────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svmsg_create_send_receive_rm() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    // Create a private queue (IPC_PRIVATE via -p flag).
    let out = Command::new(env!("CARGO_BIN_EXE_svmsg_create"))
        .args(["-cp"])
        .output()
        .expect("svmsg_create");
    assert!(
        out.status.success(),
        "create: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let msqid = parse_msqid(&String::from_utf8_lossy(&out.stdout))
        .expect("could not parse msqid from svmsg_create output");

    // Send a message of type 1.
    let out = Command::new(env!("CARGO_BIN_EXE_svmsg_send"))
        .args([&msqid.to_string(), "1", "hello"])
        .output()
        .expect("svmsg_send");
    assert!(
        out.status.success(),
        "send: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Receive with type 0 (any).
    let out = Command::new(env!("CARGO_BIN_EXE_svmsg_receive"))
        .args([&msqid.to_string()])
        .output()
        .expect("svmsg_receive");
    assert!(
        out.status.success(),
        "receive: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("hello"), "receive stdout: {s}");

    // Remove the queue.
    let out = Command::new(env!("CARGO_BIN_EXE_svmsg_rm"))
        .arg(msqid.to_string())
        .output()
        .expect("svmsg_rm");
    assert!(
        out.status.success(),
        "rm: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
