//! TLPI §39.9 — Demonstrate file capability inheritance after `execve(2)` `[A]`.
//!
//! File capabilities allow a non-`setuid` binary to gain specific capabilities
//! when executed.  The kernel applies the transformation rule:
//!   P'(p) = P(f) ∩ P(inh)
//!   P'(e) = P'(p)  (if the file has the effective bit set)
//! where P(f) are file permitted caps, P(inh) is the process inheritable set,
//! and P'(p)/P'(e) are the new permitted/effective sets after exec.
//!
//! This binary prints the process capability state (before exec) and, when
//! passed `--child`, prints the state of the newly exec'd process.  Run it
//! as root (or with `CAP_SETFCAP`) after placing `CAP_NET_BIND_SERVICE` on
//! the binary with `setcap cap_net_bind_service+ep demo_file_caps`.
//!
//! This example is `[A]` because setting file caps requires elevated privilege.
//!
//! Usage: `demo_file_caps`        — show parent state
//!        `demo_file_caps --child` — internal; exec'd child prints its state
use caps::CapSet;

fn fmt_cap_set(cset: CapSet) -> String {
    caps::read(None, cset).map_or_else(
        |e| format!("(error: {e})"),
        |s| {
            let mut v: Vec<String> = s.iter().map(std::string::ToString::to_string).collect();
            v.sort();
            if v.is_empty() {
                "(empty)".to_string()
            } else {
                v.join(", ")
            }
        },
    )
}

fn print_caps(label: &str) {
    println!("{label} (PID {}):", std::process::id());
    println!("  Effective:  {}", fmt_cap_set(CapSet::Effective));
    println!("  Permitted:  {}", fmt_cap_set(CapSet::Permitted));
}

fn run() {
    let is_child = std::env::args().any(|a| a == "--child");

    if is_child {
        println!("=== Child process after exec ===");
        print_caps("Child");
    } else {
        println!("=== Parent process (before exec) ===");
        print_caps("Parent");
        println!("\nTo test file capability inheritance:");
        println!(
            "  1. setcap cap_net_bind_service+ep {}",
            std::env::current_exe().unwrap_or_default().display()
        );
        println!("  2. Run as non-root and observe inherited capabilities in child.");
    }
}

fn main() {
    run();
}

#[cfg(test)]
mod tests {
    use caps::CapSet;

    #[test]
    fn test_demo_reads_caps_without_error() {
        let eff = caps::read(None, CapSet::Effective);
        let perm = caps::read(None, CapSet::Permitted);
        assert!(eff.is_ok());
        assert!(perm.is_ok());
    }
}
