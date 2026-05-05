use std::process::Command;

fn parse_shmid(stdout: &str) -> Option<i32> {
    stdout.lines().find_map(|l| l.trim().parse::<i32>().ok())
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
        .args(["-c", "-p", "4096"])
        .output()
        .expect("svshm_create");
    assert!(
        out.status.success(),
        "create: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let shmid = parse_shmid(&String::from_utf8_lossy(&out.stdout)).expect("could not parse shmid");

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

// ── svshm_xfr_writer / svshm_xfr_reader ──────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svshm_xfr_writer_reader_roundtrip() {
    use std::process::Stdio;

    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    // Writer reads from stdin; reader writes to stdout.
    // Pipe "hello shm\n" through the writer → shared memory → reader.
    let mut writer = Command::new(env!("CARGO_BIN_EXE_svshm_xfr_writer"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("svshm_xfr_writer");

    std::io::Write::write_all(writer.stdin.as_mut().unwrap(), b"hello shm\n").unwrap();
    drop(writer.stdin.take()); // EOF → writer sends cnt=0 terminator

    let reader_out = Command::new(env!("CARGO_BIN_EXE_svshm_xfr_reader"))
        .output()
        .expect("svshm_xfr_reader");

    writer.wait().ok();

    assert!(
        reader_out.status.success(),
        "reader exit: {:?}\nstderr: {}",
        reader_out.status,
        String::from_utf8_lossy(&reader_out.stderr)
    );
    let s = String::from_utf8_lossy(&reader_out.stdout);
    assert!(s.contains("hello shm"), "reader stdout: {s}");
}
