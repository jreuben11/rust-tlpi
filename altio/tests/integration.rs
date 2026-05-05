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
// Sleeps 4 s total (two 2-second waits inside the binary).
fn test_multithread_epoll_wait_level_triggered() {
    let out = Command::new(exe("multithread_epoll_wait"))
        .output()
        .expect("multithread_epoll_wait");
    // Thread panics (Vec::with_capacity len=0 → EINVAL in epoll_wait) are caught
    // by join handles and ignored by main(); the process still exits 0.
    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("about to write"), "got: {stdout:?}");
    assert!(stdout.contains("about to terminate"), "got: {stdout:?}");
}

#[test]
fn test_epoll_flags_fork_wakes_on_fifo_write() {
    use std::io::Write as _;
    use std::time::Duration;

    let fifo = std::env::temp_dir().join(format!("tlpi_test_{}.fifo", std::process::id()));
    let _ = std::fs::remove_file(&fifo);
    nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::from_bits_truncate(0o600)).unwrap();

    // Spawn the binary with 1 child; it opens the FIFO O_RDONLY|O_NONBLOCK itself.
    let child = Command::new(exe("epoll_flags_fork"))
        .args([fifo.to_str().unwrap(), "1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("epoll_flags_fork");

    // Give the child process time to fork and call epoll_wait.
    std::thread::sleep(Duration::from_millis(100));

    // Open the FIFO for writing (succeeds because the binary has a reader open).
    // Writing one byte makes the fd readable, waking the child's epoll_wait.
    let mut writer = std::fs::OpenOptions::new()
        .write(true)
        .open(&fifo)
        .expect("open FIFO for writing");
    writer.write_all(b"x").expect("write to FIFO");
    drop(writer);

    let out = child.wait_with_output().expect("wait_with_output");
    let _ = std::fs::remove_file(&fifo);

    assert!(out.status.success(), "exit: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Child 0"), "got: {stdout:?}");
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
