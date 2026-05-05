//! TLPI §52.4 — Create or open a POSIX message queue (`pmsg_create`).
//!
//! `mq_open(3)` creates or opens a POSIX message queue identified by a
//! slash-prefixed name like `/myqueue`.  The queue is backed by an entry in
//! `/dev/mqueue/` and persists until `mq_unlink(3)` removes it.  Attributes
//! set at creation time fix the per-queue capacity and maximum message size.
//!
//! Usage: `pmsg_create [-cx] [-m maxmsg] [-s msgsize] /mq-name`
//!   -c  O_CREAT (create if absent)   -x  O_EXCL (fail if present)
//!   -m  max messages (default 10)     -s  max message size bytes (default 2048)
use anyhow::{Context, Result};
use nix::mqueue::{MQ_OFlag, MqAttr, mq_open};
use nix::sys::stat::Mode;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut create = false;
    let mut excl = false;
    let mut maxmsg: nix::mqueue::mq_attr_member_t = 10;
    let mut msgsize: nix::mqueue::mq_attr_member_t = 2048;
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "-c" => create = true,
            "-x" => excl = true,
            "-m" => {
                i += 1;
                maxmsg = args
                    .get(i)
                    .context("missing -m value")?
                    .parse()
                    .context("-m")?;
            }
            "-s" => {
                i += 1;
                msgsize = args
                    .get(i)
                    .context("missing -s value")?
                    .parse()
                    .context("-s")?;
            }
            _ => break,
        }
        i += 1;
    }
    if i >= args.len() {
        anyhow::bail!("Usage: {} [-cx] [-m maxmsg] [-s msgsize] /mq-name", args[0]);
    }
    let name = &args[i];

    let mut flags = MQ_OFlag::O_RDWR;
    if create {
        flags |= MQ_OFlag::O_CREAT;
    }
    if excl {
        flags |= MQ_OFlag::O_EXCL;
    }

    let attr = MqAttr::new(0, maxmsg, msgsize, 0);
    // Dropping mqd closes the descriptor; no explicit mq_close needed.
    let _mqd = mq_open(
        name.as_str(),
        flags,
        Mode::from_bits_truncate(0o666),
        Some(&attr),
    )
    .map_err(|e| anyhow::anyhow!("mq_open: {e}"))?;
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

    fn unique_name() -> String {
        format!("/tlpi-test-{}-pmsgcreate", std::process::id())
    }

    #[test]
    fn test_create_open_unlink() {
        let name = unique_name();
        let attr = MqAttr::new(0, 10, 64, 0);
        let _mqd = mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("mq_open create");
        mq_unlink(name.as_str()).expect("mq_unlink");
    }

    #[test]
    fn test_open_nonexistent_fails() {
        let name = unique_name();
        assert!(mq_open(name.as_str(), MQ_OFlag::O_RDONLY, Mode::empty(), None).is_err());
    }

    #[test]
    fn test_excl_duplicate_fails() {
        let name = unique_name() + "excl";
        let attr = MqAttr::new(0, 4, 32, 0);
        let _mqd = mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        )
        .expect("first create");
        let result = mq_open(
            name.as_str(),
            MQ_OFlag::O_CREAT | MQ_OFlag::O_EXCL | MQ_OFlag::O_RDWR,
            Mode::from_bits_truncate(0o600),
            Some(&attr),
        );
        mq_unlink(name.as_str()).ok();
        assert!(result.is_err());
    }
}
