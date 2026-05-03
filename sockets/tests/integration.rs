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
