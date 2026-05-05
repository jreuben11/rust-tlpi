use std::io::Write;
use std::process::{Command, Stdio};

fn exe(name: &str) -> std::path::PathBuf {
    let mut path = std::env::current_exe().unwrap();
    path.pop(); // pop test binary name
    if path.ends_with("deps") {
        path.pop();
    }
    path.push(name);
    path
}

#[test]
fn test_simple_pipe_writes_string() {
    let out = Command::new(exe("simple_pipe"))
        .arg("hello_world")
        .output()
        .expect("simple_pipe");
    assert!(out.status.success(), "exit: {:?}", out.status);
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("hello_world"),
        "stdout: {:?}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn test_pipe_ls_wc_outputs_a_number() {
    let out = Command::new(exe("pipe_ls_wc"))
        .output()
        .expect("pipe_ls_wc");
    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let trimmed = stdout.trim();
    assert!(
        trimmed.parse::<u64>().is_ok(),
        "expected a number, got: {trimmed:?}"
    );
}

#[test]
fn test_change_case_uppercases_stdin() {
    let mut child = Command::new(exe("change_case"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("change_case");

    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"hello\n")
        .expect("write stdin");

    let out = child.wait_with_output().expect("wait");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("HELLO"),
        "expected HELLO in output, got: {stdout:?}"
    );
}

#[test]
fn test_popen_glob_exits_on_eof() {
    let out = Command::new(exe("popen_glob"))
        .stdin(Stdio::null())
        .output()
        .expect("popen_glob");
    assert!(out.status.success(), "exit: {:?}", out.status);
}

#[test]
fn test_popen_glob_matches_toml() {
    let mut child = Command::new(exe("popen_glob"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .spawn()
        .expect("popen_glob");

    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"*.toml\n")
        .expect("write stdin");

    let out = child.wait_with_output().expect("wait");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Cargo.toml"),
        "expected Cargo.toml in output, got: {stdout:?}"
    );
    assert!(
        stdout.contains("1 matching file"),
        "expected count, got: {stdout:?}"
    );
}

#[test]
#[ignore = "sleeps 1+ seconds per child — slow for CI; run manually"]
fn test_pipe_sync_waits_for_all_children() {
    let out = Command::new(exe("pipe_sync"))
        .args(["1", "1"])
        .output()
        .expect("pipe_sync");
    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Parent ready to go"));
}

#[test]
fn test_fifo_seqnum_client_gets_sequence() {
    use std::time::Duration;

    // Clean up any stale FIFO from a previous interrupted run.
    let _ = std::fs::remove_file("/tmp/seqnum_sv");

    // Spawn the server in the background.
    let mut server = Command::new(exe("fifo_seqnum_server"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn fifo_seqnum_server");

    // Wait for the server FIFO to appear (server creates it on startup).
    let fifo_path = std::path::Path::new("/tmp/seqnum_sv");
    for _ in 0..50 {
        if fifo_path.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(fifo_path.exists(), "server FIFO did not appear in 5s");

    // Run the client requesting 1 sequence number.
    let out = Command::new(exe("fifo_seqnum_client"))
        .arg("1")
        .output()
        .expect("fifo_seqnum_client");

    // Tear down the server before asserting (so cleanup always runs).
    server.kill().ok();
    server.wait().ok();
    let _ = std::fs::remove_file("/tmp/seqnum_sv");

    assert!(out.status.success(), "client exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.trim().parse::<i32>().is_ok(),
        "expected a sequence number, got: {stdout:?}"
    );
}
