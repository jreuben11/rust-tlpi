//! TLPI §27.2 (Exercise 27-2) — Implement `execlp(3)` semantics via PATH search.
//!
//! `execlp(3)` differs from `execl(3)` in one way: when the filename contains
//! no `/`, it searches the directories listed in the `PATH` environment variable
//! to find the executable. This binary implements that search manually using
//! `std::env::split_paths` and then execs the resolved path with
//! `nix::unistd::execv`.
//!
//! Algorithm (matching the POSIX specification):
//! 1. If `filename` contains `/`, treat it as a literal path and exec directly.
//! 2. Otherwise split `PATH` on `:` and for each prefix build `prefix/filename`.
//! 3. Try `execv` on each candidate; on `EACCES` note it but keep searching.
//! 4. If all attempts fail with `EACCES`, return that; otherwise return the last
//!    error (typically `ENOENT`).
//!
//! Key syscall: `execve(2)`.
//!
//! Usage: `execlp <program> [args...]`
use std::convert::Infallible;
use std::ffi::CString;
use std::path::PathBuf;

use anyhow::Result;
use nix::errno::Errno;
use nix::unistd::execv;

fn my_execlp(filename: &str, argv: &[CString]) -> nix::Result<Infallible> {
    if filename.contains('/') {
        // Filename is a path — exec directly without PATH search.
        let path = CString::new(filename).map_err(|_| Errno::EINVAL)?;
        return execv(&path, argv);
    }

    let path_var = std::env::var("PATH").unwrap_or_else(|_| ".".to_owned());
    let mut last_err = Errno::ENOENT;
    let mut found_eacces = false;

    for dir in std::env::split_paths(&path_var) {
        let mut candidate: PathBuf = if dir.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            dir
        };
        candidate.push(filename);

        let Ok(path_cstr) = CString::new(candidate.to_string_lossy().as_ref()) else {
            continue;
        };

        match execv(&path_cstr, argv) {
            Ok(inf) => return Ok(inf),
            Err(Errno::EACCES) => {
                found_eacces = true;
                last_err = Errno::EACCES;
            }
            Err(e) => last_err = e,
        }
    }

    // SUSv3: if any attempt got EACCES, that is the error to return.
    Err(if found_eacces {
        Errno::EACCES
    } else {
        last_err
    })
}

fn main() -> Result<()> {
    let cli: Vec<String> = std::env::args().collect();
    if cli.len() < 2 {
        anyhow::bail!("Usage: {} <program> [args...]", cli[0]);
    }

    let filename = &cli[1];
    let argv: Vec<CString> = cli[1..]
        .iter()
        .map(|s| CString::new(s.as_str()).map_err(|e| anyhow::anyhow!("{e}")))
        .collect::<Result<_>>()?;

    my_execlp(filename, &argv).map_err(|e| anyhow::anyhow!("execlp: {e}"))?;
    unreachable!("my_execlp only returns on error")
}
