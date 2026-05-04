//! TLPI §19 (supplement) — Recursive directory-tree watcher with inotify.
//!
//! Adds inotify watches to every directory in the subtrees given on the
//! command line. As `IN_CREATE` events arrive for new subdirectories they are
//! watched dynamically; `IN_DELETE_SELF`/`IN_MOVE_SELF` events remove the
//! corresponding entry from the watch map. A `HashMap<wd, PathBuf>` tracks
//! the watched path for each watch descriptor so events can be labelled.
//!
//! The inotify fd is created with `IN_NONBLOCK`; `poll(2)` blocks until at
//! least one event is ready, then all buffered events are drained in one pass.
//!
//! The optional `-n <loops>` flag exits after that many poll→drain cycles.
//!
//! Usage: `inotify_dtree [-n loops] pathname...`
use std::collections::HashMap;
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use rustix::fs::inotify::{self, ReadFlags as F, WatchFlags};

/// Block until the fd is readable via poll(2).
fn poll_readable(fd: std::os::unix::io::RawFd) {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    unsafe { libc::poll(std::ptr::addr_of_mut!(pfd), 1, -1) };
}

/// Add watches for `dir` and all of its subdirectories, recording wd→path.
fn watch_subtree(
    inot: &rustix::fd::OwnedFd,
    dir: &Path,
    map: &mut HashMap<i32, PathBuf>,
) -> Result<()> {
    let flags = WatchFlags::CREATE
        | WatchFlags::DELETE
        | WatchFlags::DELETE_SELF
        | WatchFlags::MOVE_SELF
        | WatchFlags::MOVED_FROM
        | WatchFlags::MOVED_TO
        | WatchFlags::ONLYDIR;
    let wd = inotify::add_watch(inot, dir, flags)
        .with_context(|| format!("add_watch({})", dir.display()))?;
    map.insert(wd, dir.to_path_buf());

    // Recurse into subdirectories.
    for entry in std::fs::read_dir(dir)
        .with_context(|| format!("read_dir({})", dir.display()))?
        .flatten()
    {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            watch_subtree(inot, &entry.path(), map)?;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();

    let max_loops: Option<usize> = if args.first().is_some_and(|a| a == "-n") {
        let n = args
            .get(1)
            .and_then(|s| s.parse().ok())
            .context("-n requires an integer")?;
        args.drain(..2);
        Some(n)
    } else {
        None
    };

    if args.is_empty() {
        bail!("Usage: inotify_dtree [-n loops] pathname...");
    }

    let inot = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)?;
    let raw_fd = inot.as_raw_fd();
    let mut wd_map: HashMap<i32, PathBuf> = HashMap::new();

    for path in &args {
        watch_subtree(&inot, Path::new(path), &mut wd_map)?;
        println!("Watching subtree rooted at {path} ({} dirs)", wd_map.len());
    }

    let mut buf = [MaybeUninit::uninit(); 4096];
    let mut loops = 0usize;

    loop {
        if max_loops.is_some_and(|max| loops >= max) {
            break;
        }

        poll_readable(raw_fd);

        let mut reader = inotify::Reader::new(&inot, &mut buf);
        loop {
            let event = match reader.next() {
                Err(rustix::io::Errno::AGAIN) => break,
                Err(e) => return Err(e.into()),
                Ok(ev) => ev,
            };

            let base = wd_map
                .get(&event.wd())
                .cloned()
                .unwrap_or_else(|| PathBuf::from("<unknown>"));
            let full = event
                .file_name()
                .map_or_else(|| base.clone(), |n| base.join(n.to_string_lossy().as_ref()));
            let mask = event.events();
            println!("{} mask={mask:?}", full.display());

            // Dynamically watch new subdirectories.
            if mask.contains(F::CREATE)
                && mask.contains(F::ISDIR)
                && let Err(e) = watch_subtree(&inot, &full, &mut wd_map)
            {
                eprintln!("watch_subtree({}): {e}", full.display());
            }

            // Remove stale entries when a dir is deleted or moved away.
            if mask.intersects(F::DELETE_SELF | F::MOVE_SELF) {
                wd_map.remove(&event.wd());
                let _ = inotify::remove_watch(&inot, event.wd());
            }
        }
        loops += 1;
    }
    Ok(())
}
