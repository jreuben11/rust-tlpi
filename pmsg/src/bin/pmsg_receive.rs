//! TLPI §52.5 — Receive a message from a POSIX message queue (`pmsg_receive`).
//!
//! `mq_receive(3)` removes the highest-priority message from the queue.
//! If the queue is empty the call blocks (unless `O_NONBLOCK` is set).
//! The receive buffer must be at least `mq_msgsize` bytes, obtained via
//! `mq_getattr(3)` before the call.
//!
//! Usage: `pmsg_receive [-n] /mq-name`
use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, mq_getattr, mq_open, mq_receive};
use nix::sys::stat::Mode;

fn recv_msg(name: &str, nonblock: bool) -> Result<(Vec<u8>, u32)> {
    let mut flags = MQ_OFlag::O_RDONLY;
    if nonblock {
        flags |= MQ_OFlag::O_NONBLOCK;
    }
    let mqd =
        mq_open(name, flags, Mode::empty(), None).map_err(|e| anyhow::anyhow!("mq_open: {e}"))?;

    // Buffer must be ≥ mq_msgsize bytes.
    let attr = mq_getattr(&mqd).map_err(|e| anyhow::anyhow!("mq_getattr: {e}"))?;
    let msgsize = usize::try_from(attr.msgsize()).expect("msgsize fits usize");
    let mut buf = vec![0u8; msgsize];
    let mut prio = 0u32;
    let n =
        mq_receive(&mqd, &mut buf, &mut prio).map_err(|e| anyhow::anyhow!("mq_receive: {e}"))?;
    buf.truncate(n);
    Ok((buf, prio))
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut nonblock = false;
    let mut i = 1usize;

    if args.get(i).is_some_and(|s| s == "-n") {
        nonblock = true;
        i += 1;
    }
    if i >= args.len() {
        anyhow::bail!("Usage: {} [-n] /mq-name", args[0]);
    }
    let name = args.get(i).context("name")?;
    let (msg, prio) = recv_msg(name, nonblock)?;
    println!("priority={prio} msg={:?}", String::from_utf8_lossy(&msg));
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
    use nix::mqueue::{MQ_OFlag, MqAttr, mq_open, mq_send, mq_unlink};
    use nix::sys::stat::Mode;

    use super::recv_msg;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-pmsgrecv", std::process::id())
    }

    #[test]
    fn test_receive_roundtrip() {
        let name = unique_name();
        let attr = MqAttr::new(0, 4, 64, 0);
        let mqd = mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("create");
        mq_send(&mqd, b"world", 3).expect("send");

        let (msg, prio) = recv_msg(&name, false).expect("receive");
        mq_unlink(name.as_str()).ok();
        assert_eq!(msg, b"world");
        assert_eq!(prio, 3);
    }

    #[test]
    fn test_receive_nonblock_empty_fails() {
        let name = unique_name() + "e";
        let attr = MqAttr::new(0, 4, 64, 0);
        mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("create");
        let result = recv_msg(&name, true);
        mq_unlink(name.as_str()).ok();
        assert!(result.is_err());
    }
}
