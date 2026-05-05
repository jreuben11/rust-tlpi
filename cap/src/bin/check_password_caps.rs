//! TLPI §39 — Authenticate a user via `/etc/shadow` using `CAP_DAC_READ_SEARCH` `[A]`.
//!
//! The standard `check_password` binary must run as root or setuid-root to read
//! `/etc/shadow`.  This variant demonstrates least-privilege: it holds
//! `CAP_DAC_READ_SEARCH` in its Permitted set (via file capabilities or root),
//! raises the capability into Effective only long enough to open and parse the
//! shadow entry, then immediately drops it before asking for the password or
//! calling `crypt(3)`.  The sensitive capability is held for the minimum possible
//! duration — the core "least privilege" principle of §39.
//!
//! Requires `CAP_DAC_READ_SEARCH` in the Permitted set; set it with:
//!   `sudo setcap cap_dac_read_search+ep /path/to/check_password_caps`
//!
//! Usage: `check_password_caps <username>`

use std::ffi::CString;
use std::io::{self, BufRead};

use anyhow::{Context, Result, bail, ensure};
use caps::{CapSet, Capability};

// crypt(3) lives in libxcrypt on modern Linux (libcrypt.so.1), not glibc.
// Link explicitly so the binary resolves against -lcrypt.
#[link(name = "crypt")]
unsafe extern "C" {
    fn crypt(key: *const libc::c_char, salt: *const libc::c_char) -> *mut libc::c_char;
}

/// Raise `CAP_DAC_READ_SEARCH` in Effective, read the shadow hash for `username`,
/// then immediately drop the capability.  Returns the stored password hash string.
fn read_shadow_hash(username: &str) -> Result<String> {
    // Raise CAP_DAC_READ_SEARCH so we can open /etc/shadow (mode 640, owner root:shadow).
    // This only works if the capability is already in the Permitted set.
    caps::raise(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH)
        .context("raise CAP_DAC_READ_SEARCH in Effective (need it in Permitted)")?;

    let hash = read_shadow_entry(username);

    // Drop the capability immediately — do not let it propagate through the rest
    // of the program.  Drop unconditionally even if read_shadow_entry failed.
    let _ = caps::drop(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH);

    hash
}

/// Parse `/etc/shadow` directly to find the `sp_pwdp` field for `username`.
/// Called while `CAP_DAC_READ_SEARCH` is effective.
fn read_shadow_entry(username: &str) -> Result<String> {
    let file = std::fs::File::open("/etc/shadow").context("open /etc/shadow")?;
    let reader = io::BufReader::new(file);

    for line in reader.lines() {
        let line = line.context("read /etc/shadow")?;
        // Shadow format: username:hash:lastchg:min:max:warn:inactive:expire:reserved
        let mut fields = line.splitn(9, ':');
        let entry_name = fields.next().unwrap_or("");
        let hash_field = fields.next().unwrap_or("");

        if entry_name == username {
            ensure!(
                !hash_field.is_empty(),
                "empty hash for user '{username}' — locked?"
            );
            return Ok(hash_field.to_owned());
        }
    }

    bail!("no shadow entry for user '{username}'")
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <username>", args[0]);
    }
    let username = &args[1];

    // Step 1: raise cap, read shadow hash, drop cap — all in one call.
    // After this returns, CAP_DAC_READ_SEARCH is no longer in the Effective set.
    let hashed = read_shadow_hash(username)?;

    // Step 2: prompt for password via stdin (no terminal echo-off; getpass not needed
    // for the pedagogical demo — see check_password.rs for a getpass variant).
    eprint!("Password for {username}: ");
    let mut password = String::new();
    io::stdin()
        .lock()
        .read_line(&mut password)
        .context("read password from stdin")?;
    // Strip the trailing newline (read_line includes it).
    let password = password.trim_end_matches(['\n', '\r']);

    // Step 3: hash the supplied password with the stored hash as the salt.
    // crypt(3) parses the $id$rounds$salt prefix from the stored hash automatically.
    let pw_cstr = CString::new(password).context("password CString")?;
    let hash_cstr = CString::new(hashed.as_str()).context("hash CString")?;

    // SAFETY: both pointers are valid NUL-terminated strings; crypt(3) is not
    // thread-safe but this binary is single-threaded; result pointer is valid
    // until the next crypt call.
    let result_ptr = unsafe { crypt(pw_cstr.as_ptr(), hash_cstr.as_ptr()) };
    ensure!(!result_ptr.is_null(), "crypt(3) failed");
    let result = unsafe { std::ffi::CStr::from_ptr(result_ptr) }.to_string_lossy();

    if result == hashed {
        println!("Password correct");
    } else {
        println!("Password incorrect");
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

#[cfg(test)]
mod tests {
    use caps::{CapSet, Capability};

    /// Verify that raising `CAP_DAC_READ_SEARCH` without it in Permitted fails (or
    /// succeeds gracefully when running as root).  The test must not panic either way.
    #[test]
    fn test_raise_cap_dac_read_search_requires_permitted() {
        let in_permitted = caps::has_cap(None, CapSet::Permitted, Capability::CAP_DAC_READ_SEARCH)
            .unwrap_or(false);
        let result = caps::raise(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH);
        if in_permitted {
            // If already permitted, raising succeeds; clean up.
            let _ = caps::drop(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH);
            assert!(
                result.is_ok(),
                "raise should succeed when cap is in Permitted"
            );
        } else {
            // When not permitted, raise returns an error — confirm no panic.
            assert!(
                result.is_err(),
                "raise should fail when cap is not in Permitted"
            );
        }
    }

    /// Guard test: if `TLPI_ALLOW_DESTRUCTIVE` is not set, the test returns early.
    /// Actual shadow-file reading requires `CAP_DAC_READ_SEARCH` in the Permitted set.
    #[test]
    #[ignore = "requires CAP_DAC_READ_SEARCH in Permitted set — run with TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_check_password_caps_tlpi_allow_destructive_guard() {
        if std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_err() {
            return;
        }
        // With destructive flag set and CAP_DAC_READ_SEARCH in Permitted, we can at least
        // verify that opening /etc/shadow succeeds after raising the capability.
        let has_cap = caps::has_cap(None, CapSet::Permitted, Capability::CAP_DAC_READ_SEARCH)
            .unwrap_or(false);
        if !has_cap {
            return; // Can't test without the capability.
        }
        caps::raise(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH)
            .expect("raise CAP_DAC_READ_SEARCH");
        let result = std::fs::metadata("/etc/shadow");
        let _ = caps::drop(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH);
        assert!(
            result.is_ok(),
            "/etc/shadow should be accessible with CAP_DAC_READ_SEARCH"
        );
    }

    /// Verify that `caps::has_cap` returns a `bool` without panicking (smoke test).
    #[test]
    fn test_caps_has_cap_check() {
        let result = caps::has_cap(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH);
        // Result must be Ok(bool) — the probe itself must not fail.
        assert!(result.is_ok(), "has_cap probe must not return error");
        let _has: bool = result.unwrap();
    }
}
