//! TLPI §8.3 — Scan the password file with `getpwent(3)`.
//!
//! `getpwent(3)` iterates through all entries in the user database, which on
//! a standard Linux system reads `/etc/passwd` (and possibly LDAP/NIS via NSS).
//! The three-function API is: `setpwent` (rewind), `getpwent` (next entry),
//! `endpwent` (close the file/connection).
//!
//! Key limitation: `getpwent` is NOT thread-safe — it returns a pointer to
//! an internal static buffer that is overwritten on every call.  The string
//! fields (`pw_name`, `pw_dir`, etc.) point into this buffer and are only
//! valid until the next `getpwent` call.
//!
//! For thread-safe iteration use the `_r` variants (`getpwent_r`); for
//! single-entry lookup by name use `getpwnam_r(3)` (see `t_getpwnam_r`).
//!
//! Key function: `getpwent(3)`.
fn main() {
    println!("{:<20} {:>6} {:>6}  Home", "Login", "UID", "GID");
    // SAFETY: setpwent/getpwent/endpwent are safe; pw pointer is valid per iteration.
    unsafe {
        // setpwent() rewinds to the start of the password database.
        libc::setpwent();
        loop {
            // getpwent() returns the next entry, or null at end-of-database.
            let pw = libc::getpwent();
            if pw.is_null() {
                break;
            }
            let name = std::ffi::CStr::from_ptr((*pw).pw_name).to_string_lossy();
            let dir = std::ffi::CStr::from_ptr((*pw).pw_dir).to_string_lossy();
            println!(
                "{:<20} {:>6} {:>6}  {dir}",
                name,
                (*pw).pw_uid,
                (*pw).pw_gid
            );
        }
        // endpwent() closes the underlying file; must be called to release resources.
        libc::endpwent();
    }
}
