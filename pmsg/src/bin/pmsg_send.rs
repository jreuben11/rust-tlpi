//! TLPI §52.5 — Send a message to a POSIX message queue (`pmsg_send`).
//!
//! `mq_send(3)` places a message on the queue with a priority value (0 = lowest).
//! The queue must have space; pass `-n` for non-blocking (`O_NONBLOCK`).
//! Messages are retrieved in priority order (highest first); equal-priority
//! messages are retrieved FIFO.
//!
//! Usage: `pmsg_send [-n] /mq-name msg [priority]`
use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_open, mq_send};
use nix::sys::stat::Mode;

fn send_msg(name: &str, msg: &[u8], prio: u32, nonblock: bool) -> Result<()> {
    let mut flags = MQ_OFlag::O_WRONLY;
    if nonblock {
        flags |= MQ_OFlag::O_NONBLOCK;
    }
    // Open for write-only; no attributes needed for an existing queue.
    let mqd =
        mq_open(name, flags, Mode::empty(), None).map_err(|e| anyhow::anyhow!("mq_open: {e}"))?;
    mq_send(&mqd, msg, prio).map_err(|e| anyhow::anyhow!("mq_send: {e}"))
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut nonblock = false;
    let mut i = 1usize;

    if args.get(i).is_some_and(|s| s == "-n") {
        nonblock = true;
        i += 1;
    }
    if i + 1 > args.len() {
        anyhow::bail!("Usage: {} [-n] /mq-name msg [priority]", args[0]);
    }
    let name = &args[i];
    let msg = args.get(i + 1).context("missing message")?.as_bytes();
    let prio: u32 = args
        .get(i + 2)
        .map_or(Ok(0), |s| s.parse().context("priority"))?;

    send_msg(name, msg, prio, nonblock)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use nix::mqueue::{MQ_OFlag, MqAttr, mq_open, mq_receive, mq_unlink};
    use nix::sys::stat::Mode;

    use super::send_msg;

    fn make_queue(name: &str) {
        let attr = MqAttr::new(0, 4, 64, 0);
        mq_open(
            name,
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("create");
    }

    fn unique_name() -> String {
        format!("/tlpi-test-{}-pmsgsndr", std::process::id())
    }

    #[test]
    fn test_send_and_receive() {
        let name = unique_name();
        make_queue(&name);
        send_msg(&name, b"hello", 5, false).expect("send");

        let mqd = mq_open(&name as &str, MQ_OFlag::O_RDONLY, Mode::empty(), None).expect("open");
        let mut buf = [0u8; 64];
        let mut prio = 0u32;
        let n = mq_receive(&mqd, &mut buf, &mut prio).expect("receive");
        mq_unlink(&name as &str).ok();
        assert_eq!(&buf[..n], b"hello");
        assert_eq!(prio, 5);
    }

    #[test]
    fn test_send_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(send_msg(&name, b"x", 0, false).is_err());
    }
}
