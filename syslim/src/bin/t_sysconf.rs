//! TLPI §11.1 — `sysconf(3)` runtime system-wide limits and capabilities.
//!
//! `sysconf(3)` returns system-wide configurable limits determined at runtime
//! (as opposed to compile-time constants).  This is necessary because Linux
//! kernels can be built with different values, and some limits can change
//! between system restarts.
//!
//! Key constants demonstrated:
//! - `PAGESIZE`: memory page size in bytes (4096 on x86-64).
//! - `CLK_TCK`: clock ticks per second (100 on most Linux kernels).
//! - `ARG_MAX`: maximum size of `exec` argument + environment list.
//! - `CHILD_MAX`: maximum simultaneous child processes (kernel-enforced).
//! - `OPEN_MAX`: maximum open file descriptors per process.
//!
//! rustix provides type-safe wrappers for the two most common constants;
//! the remaining ones fall back to `libc::sysconf` with a `_SC_*` constant.

fn sysconf_str(name: &str, var: i32) -> String {
    // SAFETY: var is a valid _SC_* constant from libc.
    // sysconf returns -1 if the constant is indeterminate (not an error per se).
    let val = unsafe { libc::sysconf(var) };
    if val == -1 {
        format!("{name}: (indeterminate)")
    } else {
        format!("{name}: {val}")
    }
}

fn main() {
    // rustix::param provides infallible, type-safe wrappers for the two most
    // frequently needed sysconf values; no unsafe or errno checking needed.
    println!("PAGESIZE: {}", rustix::param::page_size());
    println!("CLK_TCK: {}", rustix::param::clock_ticks_per_second());

    // Remaining constants require libc::sysconf.
    let items: &[(&str, i32)] = &[
        ("ARG_MAX", libc::_SC_ARG_MAX),
        ("CHILD_MAX", libc::_SC_CHILD_MAX),
        ("OPEN_MAX", libc::_SC_OPEN_MAX),
        ("STREAM_MAX", libc::_SC_STREAM_MAX),
        ("NGROUPS_MAX", libc::_SC_NGROUPS_MAX),
    ];
    for &(name, var) in items {
        println!("{}", sysconf_str(name, var));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_pagesize_positive() {
        assert!(rustix::param::page_size() > 0);
    }

    #[test]
    fn test_clk_tck_positive() {
        assert!(rustix::param::clock_ticks_per_second() > 0);
    }
}
