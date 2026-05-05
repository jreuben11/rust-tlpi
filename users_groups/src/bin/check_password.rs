//! TLPI §8.3 — Authenticate a user via `getspnam(3)` + `crypt(3)` `[C]`.
//!
//! Reads the shadow password entry for a given username, prompts for a
//! password, hashes the input with `crypt(3)` using the stored salt, and
//! compares the result to the stored hash.  Requires read access to
//! `/etc/shadow` (usually `CAP_DAC_READ_SEARCH` or group `shadow`).
//!
//! Usage: `check_password <username>`
use anyhow::{Context, Result, bail};

// crypt(3) is in libxcrypt (libcrypt.so.1) on modern Linux; getpass(3) in glibc.
#[link(name = "crypt")]
unsafe extern "C" {
    fn crypt(key: *const libc::c_char, salt: *const libc::c_char) -> *mut libc::c_char;
    fn getpass(prompt: *const libc::c_char) -> *mut libc::c_char;
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <username>", args[0]);
    }
    let username = &args[1];

    // Look up shadow entry for the user.
    let uname_cstr = std::ffi::CString::new(username.as_str()).context("username CString")?;
    // SAFETY: getspnam(3) returns a static/thread-local pointer; read before any other call.
    let spwd_ptr = unsafe { libc::getspnam(uname_cstr.as_ptr()) };
    anyhow::ensure!(
        !spwd_ptr.is_null(),
        "getspnam({username}): no shadow entry (check permissions)"
    );

    // Extract the hashed password field (algorithm prefix + salt + hash).
    let hashed = unsafe {
        std::ffi::CStr::from_ptr((*spwd_ptr).sp_pwdp)
            .to_string_lossy()
            .into_owned()
    };

    let prompt = format!("Password for {username}: \0");
    // SAFETY: getpass(3) turns off echo and reads from /dev/tty; returns static buffer.
    let pw_ptr = unsafe { getpass(prompt.as_ptr().cast()) };
    anyhow::ensure!(!pw_ptr.is_null(), "getpass failed");
    let salt_cstr = std::ffi::CString::new(hashed.as_str()).context("salt CString")?;

    // crypt(3) uses the full stored hash as salt (it parses $id$rounds$salt).
    // SAFETY: pw_ptr and salt_cstr are valid NUL-terminated strings; single-threaded.
    let result_ptr = unsafe { crypt(pw_ptr, salt_cstr.as_ptr()) };
    anyhow::ensure!(!result_ptr.is_null(), "crypt(3) failed");
    let result = unsafe { std::ffi::CStr::from_ptr(result_ptr) }.to_string_lossy();

    if result == hashed {
        println!("Authenticated");
    } else {
        eprintln!("Incorrect password");
        std::process::exit(1);
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
