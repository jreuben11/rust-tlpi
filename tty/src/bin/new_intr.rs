//! TLPI §62.1 — Change the terminal interrupt character (`new_intr`).
//!
//! Demonstrates `tcgetattr(3)` / `tcsetattr(3)` by modifying the `VINTR`
//! special character.  With no argument the interrupt character is disabled
//! (set to `_POSIX_VDISABLE`); with an argument the interrupt character is
//! set to that character (or parsed as an integer for hex/octal values).
//!
//! Usage: `new_intr [intr-char]`
use anyhow::Result;
use rustix::fd::AsFd;
use rustix::termios::{OptionalActions, SpecialCodeIndex, tcgetattr, tcsetattr};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    let intr_char: u8 = if args.len() == 1 {
        // Disable the interrupt character with the POSIX-defined "disable" value.
        // fpathconf(_PC_VDISABLE) returns 0 on Linux; the header value is 0.
        0u8
    } else if args[1].chars().next().is_some_and(|c| c.is_ascii_digit()) {
        // Numeric argument: parse as decimal, hex (0x...), or octal (0...).
        if let Some(hex) = args[1]
            .strip_prefix("0x")
            .or_else(|| args[1].strip_prefix("0X"))
        {
            u8::from_str_radix(hex, 16).map_err(|e| anyhow::anyhow!("bad hex: {e}"))?
        } else if args[1].starts_with('0') && args[1].len() > 1 {
            u8::from_str_radix(&args[1][1..], 8).map_err(|e| anyhow::anyhow!("bad octal: {e}"))?
        } else {
            args[1]
                .parse::<u8>()
                .map_err(|e| anyhow::anyhow!("bad integer: {e}"))?
        }
    } else {
        // Literal character: use its first byte.
        args[1].as_bytes()[0]
    };

    let stdin = rustix::stdio::stdin();
    let mut t = tcgetattr(stdin.as_fd()).map_err(|e| anyhow::anyhow!("tcgetattr: {e}"))?;
    t.special_codes[SpecialCodeIndex::VINTR] = intr_char;
    tcsetattr(stdin.as_fd(), OptionalActions::Flush, &t)
        .map_err(|e| anyhow::anyhow!("tcsetattr: {e}"))?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
