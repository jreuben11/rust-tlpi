//! TLPI §Appendix C — Symbolic errno name lookup.
//!
//! Maps a raw errno integer (e.g. 22) to its symbolic name (e.g. `"EINVAL"`),
//! mirroring TLPI's `ename.c` table.
//!
//! This is used in error-reporting helpers to print messages like
//! "open: ENOENT (No such file or directory)" rather than raw numbers.
//!
//! The nix crate's `Errno::from_raw` covers all Linux errno values through its
//! `Debug` implementation, which returns the symbolic name as a `&str`.
//! This avoids maintaining a manual lookup table like the C version does.
use nix::errno::Errno as NixErrno;

/// Return the symbolic name (e.g. `"EINVAL"`) for a Linux errno value.
///
/// Delegates to [`nix::errno::Errno`]'s `Debug` impl which covers all Linux errno values.
/// Returns `"UnknownErrno"` for codes not recognised by the OS.
#[must_use]
pub fn errno_name(code: i32) -> String {
    format!("{:?}", NixErrno::from_raw(code))
}

#[cfg(test)]
mod tests {
    use rustix::io::Errno;

    use super::*;

    #[test]
    fn test_known_symbolic_names() {
        assert_eq!(errno_name(Errno::PERM.raw_os_error()), "EPERM");
        assert_eq!(errno_name(Errno::NOENT.raw_os_error()), "ENOENT");
        assert_eq!(errno_name(Errno::INVAL.raw_os_error()), "EINVAL");
        assert_eq!(errno_name(Errno::AGAIN.raw_os_error()), "EAGAIN");
        assert_eq!(
            errno_name(Errno::CONNREFUSED.raw_os_error()),
            "ECONNREFUSED"
        );
        assert_eq!(errno_name(Errno::OWNERDEAD.raw_os_error()), "EOWNERDEAD");
        assert_eq!(errno_name(Errno::HWPOISON.raw_os_error()), "EHWPOISON");
    }

    #[test]
    fn test_unknown_code() {
        assert_eq!(errno_name(0), "UnknownErrno");
        assert_eq!(errno_name(9999), "UnknownErrno");
    }
}
