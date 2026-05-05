//! TLPI §62 exercise — Implement `ttyname(3)` via `/proc/self/fd/<n>` (`ttyname`).
//!
//! Rather than walking `/dev/pts` and `/dev` to match a device number (the C
//! implementation's approach), the Linux `/proc/self/fd/<n>` symlink already
//! points to the device path.  Reading it with `readlink(2)` is both simpler
//! and faster.  The program checks whether stdin/stdout/stderr are terminals and
//! prints their paths.
//!
//! Usage: `ttyname`
fn ttyname_via_proc(fd: i32) -> Option<String> {
    let link = format!("/proc/self/fd/{fd}");
    // Only resolve if the fd is actually a terminal.
    // SAFETY: isatty is safe to call with any fd value.
    if unsafe { libc::isatty(fd) } == 0 {
        return None;
    }
    std::fs::read_link(&link)
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

fn main() {
    for (name, fd) in [("stdin", 0i32), ("stdout", 1), ("stderr", 2)] {
        match ttyname_via_proc(fd) {
            Some(path) => println!("{name} -> {path}"),
            None => println!("{name} -> (not a terminal)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ttyname_bad_fd() {
        // A non-existent fd is not a terminal.
        assert!(ttyname_via_proc(999).is_none());
    }

    #[test]
    fn test_ttyname_regular_file() {
        // A regular file fd is not a terminal.
        let f = tempfile::NamedTempFile::new().expect("tempfile");
        let fd = std::os::unix::io::IntoRawFd::into_raw_fd(f.reopen().expect("reopen"));
        assert!(ttyname_via_proc(fd).is_none());
        // SAFETY: close the raw fd we just opened.
        unsafe { libc::close(fd) };
    }
}
