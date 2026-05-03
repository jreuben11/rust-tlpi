//! TLPI §44.5 — glob patterns via `std::process::Command` (analogous to `popen(3)`).
//!
//! Reads glob patterns from stdin, runs `ls -d <pattern>` for each, prints results.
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

        // Validate: only alphanumerics, _, *, ?, [, ^, -, ], .
        if let Some(bad) = pat
            .chars()
            .find(|c| !c.is_alphanumeric() && !"_*?[^-].".contains(*c))
        {
            println!("Bad pattern character: {bad}");
            continue;
        }

        // Shell expands the glob; pattern is validated above to safe chars only.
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
