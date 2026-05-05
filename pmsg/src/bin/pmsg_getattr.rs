//! TLPI §52.4 — Display attributes of a POSIX message queue (`pmsg_getattr`).
//!
//! `mq_getattr(3)` fills an `mq_attr` struct with the queue's current state:
//! the nonblock flag, maximum message count, max message size, and the number
//! of messages currently queued.  These attributes (except curmsgs) are fixed
//! at creation time and cannot be changed afterwards.
//!
//! Usage: `pmsg_getattr /mq-name`
use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_getattr, mq_open};
use nix::sys::stat::Mode;

fn get_attr(name: &str) -> Result<nix::mqueue::MqAttr> {
    let mqd = mq_open(name, MQ_OFlag::O_RDONLY, Mode::empty(), None)
        .map_err(|e| anyhow::anyhow!("mq_open: {e}"))?;
    mq_getattr(&mqd).map_err(|e| anyhow::anyhow!("mq_getattr: {e}"))
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /mq-name", args[0]);
    }
    let name = args.get(1).context("name")?;
    let attr = get_attr(name)?;
    println!("Maximum messages:   {}", attr.maxmsg());
    println!("Maximum msg size:   {}", attr.msgsize());
    println!("Current messages:   {}", attr.curmsgs());
    println!(
        "Nonblock flag:      {}",
        if attr.flags() != 0 { "set" } else { "unset" }
    );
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
    use nix::mqueue::{MQ_OFlag, MqAttr, mq_open, mq_unlink};
    use nix::sys::stat::Mode;

    use super::get_attr;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-pmsgattr", std::process::id())
    }

    #[test]
    fn test_getattr_returns_creation_params() {
        let name = unique_name();
        let attr = MqAttr::new(0, 5, 128, 0);
        mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("create");

        let got = get_attr(&name).expect("getattr");
        mq_unlink(name.as_str()).ok();
        assert_eq!(got.maxmsg(), 5);
        assert_eq!(got.msgsize(), 128);
        assert_eq!(got.curmsgs(), 0);
    }

    #[test]
    fn test_getattr_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(get_attr(&name).is_err());
    }
}
