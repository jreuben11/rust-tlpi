//! TLPI §8.3 — Scan the password file with `getpwent(3)`.
fn main() {
    println!("{:<20} {:>6} {:>6}  Home", "Login", "UID", "GID");
    // SAFETY: setpwent/getpwent/endpwent are safe; pw pointer is valid per iteration.
    unsafe {
        libc::setpwent();
        loop {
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
        libc::endpwent();
    }
}
