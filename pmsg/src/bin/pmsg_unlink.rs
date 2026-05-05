//! TLPI §52.4 — Remove a POSIX message queue (`pmsg_unlink`).
//!
//! `mq_unlink(3)` removes the queue name from `/dev/mqueue/`.  If any
//! processes still have the queue open, the queue persists until the last
//! descriptor is closed; new opens using the same name create a fresh queue.
//!
//! Usage: `pmsg_unlink /mq-name`
use anyhow::{Context, Result};
use nix::mqueue::mq_unlink;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /mq-name", args[0]);
    }
    let name = args.get(1).context("name")?;
    mq_unlink(name.as_str()).map_err(|e| anyhow::anyhow!("mq_unlink: {e}"))
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use nix::mqueue::{MQ_OFlag, MqAttr, mq_open, mq_unlink};
    use nix::sys::stat::Mode;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-pmsgunlnk", std::process::id())
    }

    #[test]
    fn test_unlink_existing() {
        let name = unique_name();
        let attr = MqAttr::new(0, 4, 32, 0);
        mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("create");
        mq_unlink(name.as_str()).expect("unlink");
    }

    #[test]
    fn test_unlink_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(mq_unlink(name.as_str()).is_err());
    }
}
