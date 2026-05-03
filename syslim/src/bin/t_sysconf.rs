//! TLPI §11.1 — `sysconf(3)` runtime limits.
//!
//! `_SC_PAGESIZE` and `_SC_CLK_TCK` are replaced with `rustix::param` wrappers;
//! the remaining constants are fetched via `libc::sysconf`.

fn sysconf_str(name: &str, var: i32) -> String {
    // SAFETY: var is a valid _SC_* constant from libc.
    let val = unsafe { libc::sysconf(var) };
    if val == -1 {
        format!("{name}: (indeterminate)")
    } else {
        format!("{name}: {val}")
    }
}

fn main() {
    // Two constants have first-class rustix wrappers; use them directly.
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
