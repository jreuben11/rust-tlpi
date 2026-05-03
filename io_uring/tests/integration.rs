use std::io::Write as _;
use std::process::Command;

fn exe(name: &str) -> std::path::PathBuf {
    let mut path = std::env::current_exe().unwrap();
    path.pop();
    if path.ends_with("deps") {
        path.pop();
    }
    path.push(name);
    path
}

#[test]
fn test_basic_read_reads_file() {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    tmp.write_all(b"hello io_uring\n").unwrap();
    let out = Command::new(exe("basic_read"))
        .arg(tmp.path())
        .output()
        .expect("basic_read");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello io_uring"), "got: {stdout:?}");
}

#[test]
fn test_fixed_buffers_reads_file() {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    tmp.write_all(b"fixed buffer read\n").unwrap();
    let out = Command::new(exe("fixed_buffers"))
        .arg(tmp.path())
        .output()
        .expect("fixed_buffers");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("fixed buffer read"), "got: {stdout:?}");
}

#[test]
fn test_linked_ops_write_then_read() {
    let out = Command::new(exe("linked_ops"))
        .output()
        .expect("linked_ops");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Write CQE"), "got: {stdout:?}");
    assert!(stdout.contains("Read  CQE"), "got: {stdout:?}");
    assert!(stdout.contains("hello linked io_uring"), "got: {stdout:?}");
}

#[test]
fn test_multishot_accept_two_connections() {
    let out = Command::new(exe("multishot_accept"))
        .output()
        .expect("multishot_accept");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Accepted"), "got: {stdout:?}");
    assert!(
        stdout.contains("IORING_ACCEPT_MULTISHOT"),
        "got: {stdout:?}"
    );
}

#[test]
fn test_registered_ring_reads_after_registration() {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    tmp.write_all(b"registered ring\n").unwrap();
    let out = Command::new(exe("registered_ring"))
        .arg(tmp.path())
        .output()
        .expect("registered_ring");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("registered at slot"), "stdout: {stdout:?}");
}
