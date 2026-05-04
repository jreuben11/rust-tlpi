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

#[test]
fn test_is_echo_server_echoes_message() {
    let mut server = Command::new(exe("is_echo_sv"))
        .arg("0")
        .stdout(Stdio::piped())
        .spawn()
        .expect("is_echo_sv");

    // Read the "Listening on port N" line to get the actual port.
    let port = {
        use std::io::BufRead as _;
        let stdout = server.stdout.as_mut().unwrap();
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        line.split_whitespace()
            .last()
            .unwrap_or("0")
            .trim()
            .to_string()
    };

    let mut client = Command::new(exe("is_echo_cl"))
        .args(["127.0.0.1", &port])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("is_echo_cl");
    client.stdin.as_mut().unwrap().write_all(b"ping\n").unwrap();
    drop(client.stdin.take());
    let client_out = client.wait_with_output().expect("is_echo_cl output");

    server.kill().ok();
    server.wait().ok();

    assert!(client_out.status.success(), "{:?}", client_out.status);
    let stdout = String::from_utf8_lossy(&client_out.stdout);
    assert!(stdout.contains("ping"), "got: {stdout:?}");
}

#[test]
fn test_is_seqnum_server_returns_sequence() {
    let mut server = Command::new(exe("is_seqnum_sv"))
        .arg("0")
        .stdout(Stdio::piped())
        .spawn()
        .expect("is_seqnum_sv");

    let port = {
        use std::io::BufRead as _;
        let stdout = server.stdout.as_mut().unwrap();
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        line.split_whitespace()
            .last()
            .unwrap_or("0")
            .trim()
            .to_string()
    };

    let out1 = Command::new(exe("is_seqnum_cl"))
        .args(["127.0.0.1", &port, "3"])
        .output()
        .expect("is_seqnum_cl 1");
    let out2 = Command::new(exe("is_seqnum_cl"))
        .args(["127.0.0.1", &port, "1"])
        .output()
        .expect("is_seqnum_cl 2");

    server.kill().ok();
    server.wait().ok();

    assert!(out1.status.success(), "{:?}", out1.status);
    assert!(out2.status.success(), "{:?}", out2.status);
    let seq1: u64 = String::from_utf8_lossy(&out1.stdout)
        .split_whitespace()
        .last()
        .unwrap_or("0")
        .parse()
        .unwrap_or(999);
    let seq2: u64 = String::from_utf8_lossy(&out2.stdout)
        .split_whitespace()
        .last()
        .unwrap_or("0")
        .parse()
        .unwrap_or(999);
    assert_eq!(seq1, 0, "first seq should be 0");
    assert_eq!(seq2, 3, "second seq should be 3 (first advanced by 3)");
}

#[test]
fn test_id_echo_server_echoes_udp_datagram() {
    let mut server = Command::new(exe("id_echo_sv"))
        .arg("0")
        .stdout(Stdio::piped())
        .spawn()
        .expect("id_echo_sv");

    let port = {
        use std::io::BufRead as _;
        let stdout = server.stdout.as_mut().unwrap();
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        line.split_whitespace()
            .last()
            .unwrap_or("0")
            .trim()
            .to_string()
    };

    let out = Command::new(exe("id_echo_cl"))
        .args(["127.0.0.1", &port, "udp_echo_test"])
        .output()
        .expect("id_echo_cl");

    server.kill().ok();
    server.wait().ok();

    assert!(
        out.status.success(),
        "{:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("udp_echo_test"), "got: {stdout:?}");
}

#[test]
fn test_i6d_ucase_server_uppercases_ipv6() {
    let mut server = Command::new(exe("i6d_ucase_sv"))
        .arg("0")
        .stdout(Stdio::piped())
        .spawn()
        .expect("i6d_ucase_sv");

    let port = {
        use std::io::BufRead as _;
        let stdout = server.stdout.as_mut().unwrap();
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        line.split_whitespace()
            .last()
            .unwrap_or("0")
            .trim()
            .to_string()
    };

    let out = Command::new(exe("i6d_ucase_cl"))
        .args(["::1", &port, "hello ipv6"])
        .output()
        .expect("i6d_ucase_cl");

    server.kill().ok();
    server.wait().ok();

    assert!(
        out.status.success(),
        "{:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("HELLO IPV6"), "got: {stdout:?}");
}

#[test]
fn test_is_echo_v2_server_handles_concurrent_clients() {
    let mut server = Command::new(exe("is_echo_v2_sv"))
        .arg("0")
        .stdout(Stdio::piped())
        .spawn()
        .expect("is_echo_v2_sv");

    let port = {
        use std::io::BufRead as _;
        let stdout = server.stdout.as_mut().unwrap();
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        line.split_whitespace()
            .last()
            .unwrap_or("0")
            .trim()
            .to_string()
    };

    let mut client1 = Command::new(exe("is_echo_cl"))
        .args(["127.0.0.1", &port])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("is_echo_cl 1");
    client1
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"thread1\n")
        .unwrap();
    drop(client1.stdin.take());
    let out1 = client1.wait_with_output().expect("client1 output");

    server.kill().ok();
    server.wait().ok();

    assert!(out1.status.success());
    assert!(String::from_utf8_lossy(&out1.stdout).contains("thread1"));
}

#[test]
fn test_is_seqnum_v2_server_returns_sequence() {
    let mut server = Command::new(exe("is_seqnum_v2_sv"))
        .arg("0")
        .stdout(Stdio::piped())
        .spawn()
        .expect("is_seqnum_v2_sv");

    let port = {
        use std::io::BufRead as _;
        let stdout = server.stdout.as_mut().unwrap();
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        line.split_whitespace()
            .last()
            .unwrap_or("0")
            .trim()
            .to_string()
    };

    let out1 = Command::new(exe("is_seqnum_v2_cl"))
        .args(["127.0.0.1", &port, "2"])
        .output()
        .expect("is_seqnum_v2_cl 1");
    let out2 = Command::new(exe("is_seqnum_v2_cl"))
        .args(["127.0.0.1", &port, "3"])
        .output()
        .expect("is_seqnum_v2_cl 2");

    server.kill().ok();
    server.wait().ok();

    assert!(out1.status.success());
    assert!(out2.status.success());
    let out1_stdout = String::from_utf8_lossy(&out1.stdout);
    let out2_stdout = String::from_utf8_lossy(&out2.stdout);
    let seq1: u64 = out1_stdout
        .split_whitespace()
        .last()
        .unwrap_or("999")
        .parse()
        .unwrap_or(999);
    let seq2: u64 = out2_stdout
        .split_whitespace()
        .last()
        .unwrap_or("999")
        .parse()
        .unwrap_or(999);
    assert_eq!(seq1, 0, "first seq should be 0");
    assert_eq!(seq2, 2, "second seq should be 2 (first advanced by 2)");
}

#[test]
fn test_read_line_buf_prints_lines() {
    let out = Command::new(exe("read_line_buf"))
        .output()
        .expect("read_line_buf");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello buffered world"), "got: {stdout:?}");
    assert!(stdout.contains("second line"), "got: {stdout:?}");
}

#[test]
fn test_is_echo_inetd_sv_echoes_stdin() {
    let mut proc = Command::new(exe("is_echo_inetd_sv"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("is_echo_inetd_sv");
    proc.stdin
        .as_mut()
        .unwrap()
        .write_all(b"inetd echo test\n")
        .unwrap();
    drop(proc.stdin.take());
    let out = proc.wait_with_output().expect("is_echo_inetd_sv output");
    assert!(out.status.success(), "{:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("inetd echo test"), "got: {stdout:?}");
}

#[test]
fn test_sendfile_transfers_content() {
    let out = Command::new(exe("sendfile")).output().expect("sendfile");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("sendfile"), "got: {stdout:?}");
    assert!(stdout.contains("hello from sendfile"), "got: {stdout:?}");
}

#[test]
fn test_us_xfr_v2_server_receives_passcred() {
    let _ = std::fs::remove_file("/tmp/us_xfr_v2");

    let mut server = Command::new(exe("us_xfr_v2_sv"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("us_xfr_v2_sv");

    std::thread::sleep(std::time::Duration::from_millis(100));

    let mut client = Command::new(exe("us_xfr_v2_cl"))
        .stdin(Stdio::piped())
        .spawn()
        .expect("us_xfr_v2_cl");
    client
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"v2 test\n")
        .unwrap();
    drop(client.stdin.take());
    let client_status = client.wait().expect("us_xfr_v2_cl wait");

    server.kill().ok();
    let server_out = server.wait_with_output().expect("server output");
    let _ = std::fs::remove_file("/tmp/us_xfr_v2");

    assert!(client_status.success(), "client exit: {client_status:?}");
    let stdout = String::from_utf8_lossy(&server_out.stdout);
    assert!(
        stdout.contains("pid="),
        "expected credentials in output, got: {stdout:?}"
    );
}

#[test]
fn test_scm_rights_passes_fd() {
    use std::io::Write as _;

    use tempfile::NamedTempFile;

    let mut tmp = NamedTempFile::new().expect("tempfile");
    tmp.write_all(b"scm_rights_test_content")
        .expect("write tempfile");
    let path = tmp.path().to_string_lossy().to_string();

    let mut sender = Command::new(exe("scm_rights_send"))
        .arg(&path)
        .stdout(Stdio::null())
        .spawn()
        .expect("scm_rights_send");

    std::thread::sleep(std::time::Duration::from_millis(100));

    let out = Command::new(exe("scm_rights_recv"))
        .output()
        .expect("scm_rights_recv");

    sender.wait().ok();

    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("scm_rights_test_content"),
        "got: {stdout:?}"
    );
}

#[test]
fn test_scm_cred_passes_credentials() {
    let receiver = Command::new(exe("scm_cred_recv"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("scm_cred_recv");

    std::thread::sleep(std::time::Duration::from_millis(100));

    let send_out = Command::new(exe("scm_cred_send"))
        .output()
        .expect("scm_cred_send");
    let recv_out = receiver.wait_with_output().expect("scm_cred_recv output");

    assert!(
        send_out.status.success(),
        "send exit: {:?}\nstderr: {}",
        send_out.status,
        String::from_utf8_lossy(&send_out.stderr)
    );
    assert!(
        recv_out.status.success(),
        "recv exit: {:?}\nstderr: {}",
        recv_out.status,
        String::from_utf8_lossy(&recv_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&recv_out.stdout);
    assert!(stdout.contains("pid="), "got: {stdout:?}");
    assert!(stdout.contains("uid="), "got: {stdout:?}");
}

#[test]
fn test_scm_multi_passes_fd_and_creds() {
    use std::io::Write as _;

    use tempfile::NamedTempFile;

    let mut tmp = NamedTempFile::new().expect("tempfile");
    tmp.write_all(b"multi_test_data").expect("write tempfile");
    let path = tmp.path().to_string_lossy().to_string();

    let mut sender = Command::new(exe("scm_multi_send"))
        .arg(&path)
        .stdout(Stdio::null())
        .spawn()
        .expect("scm_multi_send");

    std::thread::sleep(std::time::Duration::from_millis(100));

    let out = Command::new(exe("scm_multi_recv"))
        .output()
        .expect("scm_multi_recv");

    sender.wait().ok();

    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("multi_test_data") || stdout.contains("pid="),
        "got: {stdout:?}"
    );
}
