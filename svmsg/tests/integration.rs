use std::process::Command;

// Helper: parse the msqid printed by svmsg_create.
fn parse_msqid(stdout: &str) -> Option<i32> {
    stdout.lines().find_map(|l| l.trim().parse::<i32>().ok())
}

// ── svmsg_ls ──────────────────────────────────────────────────────────────────

#[test]
fn test_svmsg_ls_prints_header() {
    let out = Command::new(env!("CARGO_BIN_EXE_svmsg_ls"))
        .output()
        .expect("svmsg_ls");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("key"), "stdout: {s}");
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
        .args(["-c", "-p"])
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

// ── svmsg_file_server / svmsg_file_client ─────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svmsg_file_server_serves_client_request() {
    use std::process::Stdio;
    use std::time::Duration;

    use tempfile::NamedTempFile;

    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    // Write a known file the client will request.
    let mut tmp = NamedTempFile::new().expect("tempfile");
    std::io::Write::write_all(&mut tmp, b"hello from svmsg_file\n").unwrap();
    let path = tmp.path().to_string_lossy().to_string();

    // Start the server; it creates a well-known queue and loops.
    let mut server = Command::new(env!("CARGO_BIN_EXE_svmsg_file_server"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("svmsg_file_server");
    std::thread::sleep(Duration::from_millis(200));

    // Run a single client request.
    let out = Command::new(env!("CARGO_BIN_EXE_svmsg_file_client"))
        .arg(&path)
        .output()
        .expect("svmsg_file_client");

    server.kill().ok();
    server.wait().ok();

    assert!(
        out.status.success(),
        "client exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("hello from svmsg_file"), "stdout: {s}");
}
