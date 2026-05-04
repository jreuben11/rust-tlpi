//! TLPI §44.5 — Glob expansion via shell subprocess (analogous to `popen(3)`).
//!
//! `popen(3)` is a convenience wrapper around `pipe(2)` + `fork(2)` + `execve(2)`
//! that runs a shell command and exposes its output (or input) as a `FILE*`.
//! Rust's `std::process::Command` is the idiomatic equivalent. Using the shell
//! (`sh -c`) to run the command is necessary for glob expansion because the
//! kernel's `execve(2)` does not expand wildcards — only a shell does.
//! The pattern is validated before use to prevent shell injection.
//!
//! Key syscalls: `pipe(2)`, `fork(2)`, `execve(2)` (via `Command`).
//!
//! Usage: `popen_glob` (interactive; enter glob patterns on stdin)
use std::io::{BufRead, Write};
use std::process::Command;

fn main() {
    let stdin = std::io::stdin();
    loop {
        print!("pattern: ");
        std::io::stdout().flush().ok();

        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break; // EOF
        }
        let pat = line.trim_end_matches('\n').trim();
        if pat.is_empty() {
            continue;
        }

        // Allowlist glob metacharacters only; anything else (`;`, `$`, `&`, etc.)
        // could allow shell injection, since the pattern is passed verbatim to
        // `sh -c`. This mirrors the TLPI C example's hand-rolled validation.
        if let Some(bad) = pat
            .chars()
            .find(|c| !c.is_alphanumeric() && !"_*?[^-].".contains(*c))
        {
            println!("Bad pattern character: {bad}");
            continue;
        }

        // `sh -c` is required because the kernel `execve(2)` does not perform
        // glob expansion; only the shell interprets `*`, `?`, and `[...]`.
        let cmd = format!("ls -d {pat} 2>/dev/null");
        let output = Command::new("sh").args(["-c", &cmd]).output();

        match output {
            Err(e) => println!("Command failed: {e}"),
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut count = 0usize;
                for name in text.lines() {
                    println!("{name}");
                    count += 1;
                }
                println!(
                    "    {count} matching file{}",
                    if count == 1 { "" } else { "s" }
                );
                let code = out.status.code().unwrap_or(-1);
                println!("    pclose() status = {code:#x}");
            }
        }
    }
}
