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
    use super::*;

    #[test]
    fn test_known_symbolic_names() {
        assert_eq!(errno_name(libc::EPERM), "EPERM");
        assert_eq!(errno_name(libc::ENOENT), "ENOENT");
        assert_eq!(errno_name(libc::EINVAL), "EINVAL");
        assert_eq!(errno_name(libc::EAGAIN), "EAGAIN");
        assert_eq!(errno_name(libc::ECONNREFUSED), "ECONNREFUSED");
        assert_eq!(errno_name(libc::EOWNERDEAD), "EOWNERDEAD");
        assert_eq!(errno_name(libc::EHWPOISON), "EHWPOISON");
    }

    #[test]
    fn test_unknown_code() {
        assert_eq!(errno_name(0), "UnknownErrno");
        assert_eq!(errno_name(9999), "UnknownErrno");
    }
}
