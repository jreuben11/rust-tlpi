//! TLPI §11.1 — `uname(2)`: query kernel and system identity information.
//!
//! `uname(2)` fills a `utsname` struct with NUL-terminated strings describing
//! the running kernel.  Useful for:
//! - Checking the kernel version before using a feature (e.g., `io_uring` needs ≥ 5.1).
//! - Displaying system information (as `uname -a` does).
//! - Determining the machine architecture for binary selection.
//!
//! Fields: `sysname` ("Linux"), `nodename` (hostname), `release` (kernel version
//! string, e.g. "6.8.0-110-generic"), `version` (build date/config info),
//! `machine` (hardware class, e.g. `"x86_64"`).
//!
//! Key syscall: `uname(2)`. Crate: `rustix::system::uname()`.
use rustix::system::uname;

fn main() {
    let info = uname();
    // sysname: always "Linux" on Linux systems.
    println!("sysname:  {}", info.sysname().to_string_lossy());
    // nodename: the system's network hostname (same as `hostname(1)`).
    println!("nodename: {}", info.nodename().to_string_lossy());
    // release: the kernel version string (e.g. "6.8.0-110-generic").
    println!("release:  {}", info.release().to_string_lossy());
    // version: the kernel build timestamp and build number.
    println!("version:  {}", info.version().to_string_lossy());
    // machine: CPU architecture ("x86_64", "aarch64", etc.).
    println!("machine:  {}", info.machine().to_string_lossy());
}

#[cfg(test)]
mod tests {
    use rustix::system::uname;

    #[test]
    fn test_uname_sysname_is_linux() {
        let info = uname();
        assert_eq!(info.sysname().to_string_lossy(), "Linux");
    }
}
