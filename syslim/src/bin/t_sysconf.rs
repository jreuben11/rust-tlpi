//! TLPI §11.1 — `sysconf(3)` runtime limits.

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
    let items: &[(&str, i32)] = &[
        ("ARG_MAX", libc::_SC_ARG_MAX),
        ("CHILD_MAX", libc::_SC_CHILD_MAX),
        ("OPEN_MAX", libc::_SC_OPEN_MAX),
        ("STREAM_MAX", libc::_SC_STREAM_MAX),
        ("PAGESIZE", libc::_SC_PAGESIZE),
        ("CLK_TCK", libc::_SC_CLK_TCK),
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
        // SAFETY: _SC_PAGESIZE is always a valid constant.
        let ps = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        assert!(ps > 0);
    }
}
