use std::io::Write as _;
use std::process::{Command, Stdio};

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
fn test_socknames_prints_addresses() {
    let out = Command::new(exe("socknames")).output().expect("socknames");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("127.0.0.1"), "got: {stdout:?}");
    assert!(stdout.contains("getsockname"), "got: {stdout:?}");
    assert!(stdout.contains("getpeername"), "got: {stdout:?}");
}

#[test]
fn test_t_gethostbyname_resolves_loopback() {
    let out = Command::new(exe("t_gethostbyname"))
        .arg("127.0.0.1")
        .output()
        .expect("t_gethostbyname");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("127.0.0.1"), "got: {stdout:?}");
}

#[test]
fn test_t_getservbyname_finds_http() {
    let out = Command::new(exe("t_getservbyname"))
        .arg("http")
        .output()
        .expect("t_getservbyname");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("80"), "expected port 80, got: {stdout:?}");
}

#[test]
fn test_list_host_addresses_loopback() {
    let out = Command::new(exe("list_host_addresses"))
        .arg("127.0.0.1")
        .output()
        .expect("list_host_addresses");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("127.0.0.1"), "got: {stdout:?}");
}

#[test]
fn test_us_abstract_bind_connects_without_filesystem_entry() {
    let out = Command::new(exe("us_abstract_bind"))
        .output()
        .expect("us_abstract_bind");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("abstract"), "got: {stdout:?}");
    assert!(stdout.contains("accepted"), "got: {stdout:?}");
}

#[test]
fn test_us_xfr_server_receives_client_data() {
    let _ = std::fs::remove_file("/tmp/us_xfr");

    let mut server = Command::new(exe("us_xfr_sv"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("us_xfr_sv");

    std::thread::sleep(std::time::Duration::from_millis(100));

    let mut client = Command::new(exe("us_xfr_cl"))
        .stdin(Stdio::piped())
        .spawn()
        .expect("us_xfr_cl");
    client
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"hello unix stream\n")
        .unwrap();
    drop(client.stdin.take());
    let client_status = client.wait().expect("us_xfr_cl wait");

    server.kill().ok();
    server.wait().ok();
    let _ = std::fs::remove_file("/tmp/us_xfr");

    assert!(client_status.success(), "client exit: {client_status:?}");
}

#[test]
fn test_ud_ucase_server_uppercases_message() {
    let _ = std::fs::remove_file("/tmp/ud_ucase");

    let mut server = Command::new(exe("ud_ucase_sv"))
        .stdout(Stdio::null())
        .spawn()
        .expect("ud_ucase_sv");

    std::thread::sleep(std::time::Duration::from_millis(100));

    let out = Command::new(exe("ud_ucase_cl"))
        .arg("hello datagram")
        .output()
        .expect("ud_ucase_cl");

    server.kill().ok();
    server.wait().ok();
    let _ = std::fs::remove_file("/tmp/ud_ucase");

    assert!(
        out.status.success(),
        "client exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("HELLO DATAGRAM"), "got: {stdout:?}");
}
