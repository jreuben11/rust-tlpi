//! TLPI §46.7 — List all `SysV` message queues (`svmsg_ls`).
//!
//! Linux exposes all existing message queues through `/proc/sysvipc/msg`.
//! Each line (after the header) contains space-separated fields including
//! the queue key, msqid, permissions, byte count, and message count.
//! This avoids iterating over all possible IDs with `msgctl(MSG_STAT)`.
//!
//! Usage: `svmsg_ls`
use anyhow::Result;

fn list_queues() -> Result<String> {
    std::fs::read_to_string("/proc/sysvipc/msg")
        .map_err(|e| anyhow::anyhow!("/proc/sysvipc/msg: {e}"))
}

fn run() -> Result<()> {
    let content = list_queues()?;
    print!("{content}");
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
    use super::list_queues;

    #[test]
    fn test_list_queues_returns_header() {
        let content = list_queues().expect("list");
        // /proc/sysvipc/msg always has a header line with "key" in it.
        assert!(content.contains("key"), "unexpected content: {content}");
    }
}
