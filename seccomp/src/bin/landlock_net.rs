//! TLPI §63.7 — Landlock v4 network bind/connect restrictions `[A]`.
//!
//! Landlock v4 (Linux 6.7+) extends the LSM to control TCP socket operations:
//! `LANDLOCK_ACCESS_NET_BIND_TCP` prevents binding to ports not in the ruleset,
//! `LANDLOCK_ACCESS_NET_CONNECT_TCP` prevents connecting to ports not allowed.
//!
//! This binary restricts itself to only binding on port 8080, then verifies
//! that binding to port 80 is denied while port 8080 is allowed.  On kernels
//! that don't support `ABI::V4`, Landlock degrades gracefully.
//!
//! Usage: `landlock_net`
use anyhow::{Context, Result};
use landlock::{
    ABI, Access, AccessNet, NetPort, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus,
};

fn run() -> Result<()> {
    let abi = ABI::V4;

    let status = Ruleset::default()
        .handle_access(AccessNet::from_all(abi))
        .context("handle_access net")?
        .create()
        .context("create ruleset")?
        // Allow bind on port 8080 only.
        .add_rule(NetPort::new(8080, AccessNet::BindTcp))
        .context("add bind 8080 rule")?
        .restrict_self()
        .context("restrict_self")?;

    match status.ruleset {
        RulesetStatus::FullyEnforced => println!("Landlock v4 net: fully enforced"),
        RulesetStatus::PartiallyEnforced => {
            println!("Landlock v4 net: partially enforced (kernel < 6.7?)");
        }
        RulesetStatus::NotEnforced => println!("Landlock v4 net: NOT enforced"),
    }

    // Attempt bind on blocked port 80 — should fail with EACCES if enforced.
    let sock80 = std::net::TcpListener::bind("127.0.0.1:80");
    match sock80 {
        Err(e) if e.raw_os_error() == Some(libc::EACCES) => {
            println!("bind(:80) blocked by Landlock (EACCES) — as expected");
        }
        Err(e) => println!("bind(:80) failed: {e}"),
        Ok(_) => println!("bind(:80) succeeded (Landlock not enforced or running as root)"),
    }

    // Attempt bind on allowed port 8080 — should succeed (if port is free).
    let sock8080 = std::net::TcpListener::bind("127.0.0.1:8080");
    match sock8080 {
        Ok(_) => println!("bind(:8080) OK — allowed by Landlock"),
        Err(e) if e.raw_os_error() == Some(libc::EADDRINUSE) => {
            println!("bind(:8080) EADDRINUSE (port busy, but Landlock allowed the attempt)");
        }
        Err(e) => println!("bind(:8080) failed: {e}"),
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
    use landlock::{ABI, Access, AccessNet, Ruleset, RulesetAttr};

    #[test]
    fn test_net_ruleset_creation() {
        let abi = ABI::V4;
        // Creating the ruleset object itself doesn't load it; should succeed on any kernel.
        let result = Ruleset::default().handle_access(AccessNet::from_all(abi));
        assert!(result.is_ok(), "handle_access net: {result:?}");
    }
}
