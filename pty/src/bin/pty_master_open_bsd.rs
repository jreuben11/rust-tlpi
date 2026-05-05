//! TLPI §64.2 — BSD-style pseudoterminal master scan (obsolete approach).
//!
//! Before POSIX standardised `posix_openpt(3)`, BSD systems allocated pty
//! pairs by scanning a fixed namespace: masters were `/dev/pty[p-z][0-9a-f]`
//! and the corresponding slaves were `/dev/tty[p-z][0-9a-f]`.  A process
//! iterated through masters until one opened successfully (indicating it was
//! free), then opened the paired slave by name.
//!
//! On modern Linux the `/dev/pty[XY]` devices do not exist; this binary shows
//! the historical algorithm and exits with an informational message when no
//! device is found.  Use `pty_master_open` for the current POSIX approach.
//!
//! Usage: `pty_master_open_bsd`
use rustix::fs::{Mode, OFlags};

const LETTERS: &[u8] = b"pqrstuvwxyz";
const DIGITS: &[u8] = b"0123456789abcdef";

/// Try to open a BSD-style pty master from `/dev/ptyXY`, returning
/// the master fd and the corresponding slave path `/dev/ttyXY` on success.
fn bsd_pty_master_open() -> Option<(std::os::fd::OwnedFd, String)> {
    for &letter in LETTERS {
        for &digit in DIGITS {
            let master_path = format!("/dev/pty{}{}", letter as char, digit as char);
            if let Ok(fd) = rustix::fs::open(&master_path, OFlags::RDWR, Mode::empty()) {
                let slave_path = format!("/dev/tty{}{}", letter as char, digit as char);
                return Some((fd, slave_path));
            }
        }
    }
    None
}

fn main() {
    if let Some((master_fd, slave_path)) = bsd_pty_master_open() {
        println!(
            "Opened BSD pty master fd {} → slave {}",
            std::os::fd::AsRawFd::as_raw_fd(&master_fd),
            slave_path
        );
    } else {
        println!(
            "No free BSD-style pty found under /dev/pty[{}-{}][0-9a-f].",
            LETTERS[0] as char,
            LETTERS[LETTERS.len() - 1] as char
        );
        println!("Modern Linux uses POSIX pty (posix_openpt/ptsname); try pty_master_open.");
    }
}
