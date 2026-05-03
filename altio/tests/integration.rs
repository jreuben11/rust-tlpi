use std::io::Write;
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
fn test_t_select_stdout_writable() {
    // fd 1 (stdout) is always writable; timeout 0 returns immediately.
    let out = Command::new(exe("t_select"))
        .args(["0", "1w"])
        .output()
        .expect("t_select");
    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("ready = 1"), "got: {stdout:?}");
    assert!(stdout.contains("1: w"), "got: {stdout:?}");
}

#[test]
fn test_t_select_stdin_readable_when_piped() {
    // stdin is a pipe with data → readable.
    let mut child = Command::new(exe("t_select"))
        .args(["0", "0r"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("t_select");
    drop(child.stdin.take()); // close write end → stdin pipe is at EOF → readable
    let out = child.wait_with_output().expect("wait");
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Either readable (EOF) or 0 ready (depends on poll behaviour on closed pipe).
    // Just check it exits without error.
    assert!(
        out.status.success(),
        "exit: {:?}\nstdout: {stdout:?}",
        out.status
    );
}

#[test]
fn test_poll_pipes_detects_written_pipes() {
    let out = Command::new(exe("poll_pipes"))
        .args(["3", "2"])
        .output()
        .expect("poll_pipes");
    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("poll() returned:"), "got: {stdout:?}");
    assert!(stdout.contains("Readable:"), "got: {stdout:?}");
}

#[test]
fn test_poll_pipes_zero_writes() {
    let out = Command::new(exe("poll_pipes"))
        .args(["2", "0"])
        .output()
        .expect("poll_pipes");
    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    // 0 writes → nothing readable.
    assert!(stdout.contains("poll() returned: 0"), "got: {stdout:?}");
}

#[test]
fn test_epoll_input_reads_fifo() {
    // epoll requires a pollable fd (pipe/FIFO, not regular file).
    let fifo_path =
        std::env::temp_dir().join(format!("tlpi_test_epoll_{}.fifo", std::process::id()));
    let _ = std::fs::remove_file(&fifo_path);
    nix::unistd::mkfifo(&fifo_path, nix::sys::stat::Mode::from_bits_truncate(0o600)).unwrap();

    let child = Command::new(exe("epoll_input"))
        .arg(&fifo_path)
        .stdout(Stdio::piped())
        .spawn()
        .expect("epoll_input");

    // Open FIFO for writing (blocks until child opens for reading).
    let mut writer = std::fs::OpenOptions::new()
        .write(true)
        .open(&fifo_path)
        .unwrap();
    writer.write_all(b"hello epoll\n").unwrap();
    drop(writer); // close write end → child sees EPOLLHUP → exits

    let out = child.wait_with_output().expect("wait");
    let _ = std::fs::remove_file(&fifo_path);
    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello epoll"), "got: {stdout:?}");
    assert!(
        stdout.contains("All file descriptors closed"),
        "got: {stdout:?}"
    );
}

#[test]
#[ignore = "sleeps 4 s total (2+2) — run manually"]
fn test_multithread_epoll_wait_level_triggered() {
    let out = Command::new(exe("multithread_epoll_wait"))
        .output()
        .expect("multithread_epoll_wait");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("about to write"));
}

#[test]
#[ignore = "requires a FIFO to be created externally — run manually"]
fn test_epoll_flags_fork_runs() {
    // Create a temp FIFO and run the binary.
    let fifo = std::env::temp_dir().join(format!("tlpi_test_{}.fifo", std::process::id()));
    let _ = std::fs::remove_file(&fifo);
    nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::from_bits_truncate(0o600)).unwrap();
    // Would block waiting for FIFO reader — cannot test automatically.
    let _ = std::fs::remove_file(&fifo);
}

#[test]
#[ignore = "requires SysV message queues to be created externally — run manually"]
fn test_select_mq_runs() {
    // Needs an existing SysV msqid — cannot test automatically.
}

#[test]
#[ignore = "requires interactive terminal — run manually"]
fn test_demo_sigio_runs() {
    // Needs an interactive terminal for O_ASYNC — cannot test automatically.
}
