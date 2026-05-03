/// TLPI §15.3 — `chown(2)` / `lchown(2)`.
///
/// Usage: `t_chown` file uid|skip gid|skip
///   uid/gid: numeric value or literal `skip` to leave unchanged.
use anyhow::{Context, Result};
use rustix::fs::{Gid, Uid, chown, stat};

fn parse_id<T, F>(s: &str, label: &str, wrap: F) -> Result<Option<T>>
where
    F: Fn(u32) -> T,
{
    if s == "skip" {
        Ok(None)
    } else {
        let v: u32 = s
            .parse()
            .with_context(|| format!("{label} must be a uint or 'skip'"))?;
        Ok(Some(wrap(v)))
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 4, "Usage: {} file uid|skip gid|skip", args[0]);

    let path = &args[1];
    let owner = parse_id(&args[2], "uid", Uid::from_raw)?;
    let group = parse_id(&args[3], "gid", Gid::from_raw)?;

    chown(path, owner, group).with_context(|| format!("chown({path})"))?;

    let st = stat(path).with_context(|| format!("stat({path})"))?;
    println!("uid={} gid={}", st.st_uid, st.st_gid);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
