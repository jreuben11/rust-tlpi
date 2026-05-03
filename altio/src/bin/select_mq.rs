//! TLPI §63 exercise — `select(2)` on `SysV` message queues via child/pipe bridge.
//!
//! Forks one child per `SysV` message queue ID (passed on command line).
//! Each child blocks on `msgrcv`, forwarding messages through a pipe.
//! The parent uses `select` on stdin + the pipe to handle both inputs.
//!
//! Usage: `select_mq msqid...`
//!
//! Create queues first: `ipcmk -Q` and send with `msgsnd(1)` or `msg_send`.
use std::mem::MaybeUninit;
use std::os::fd::{BorrowedFd, IntoRawFd};

use anyhow::{Context, Result, bail};
use nix::sys::select::{FdSet, select};
use nix::unistd::{ForkResult, fork};
use rustix::pipe::pipe;

const BUF_SIZE: usize = 200;
const MAX_MTEXT: usize = 400;

// Binary layout written to the pipe by each child:
// [msqid: i32][len: i32][mtype: i64][mtext: up to MAX_MTEXT bytes]
const HEADER_SIZE: usize = 16; // 4+4+8

#[repr(C)]
struct MsgBuf {
    mtype: libc::c_long,
    mtext: [u8; MAX_MTEXT],
}

fn child_monitor(msqid: libc::c_int, write_raw: i32) {
    let mut msg: MaybeUninit<MsgBuf> = MaybeUninit::uninit();
    loop {
        // SAFETY: msgrcv fills msg in place; MsgBuf has no padding issues.
        let msg_len = unsafe { libc::msgrcv(msqid, msg.as_mut_ptr().cast(), MAX_MTEXT, 0, 0) };
        if msg_len < 0 {
            eprintln!("msgrcv: {}", std::io::Error::last_os_error());
            break;
        }
        // SAFETY: msgrcv initialised msg_len bytes of mtext and mtype.
        let msg = unsafe { msg.assume_init_ref() };
        let mlen = msg_len.cast_unsigned();

        // Build packet: [msqid i32][len i32][mtype i64][mtext]
        let mut pkt = vec![0u8; HEADER_SIZE + mlen];
        pkt[0..4].copy_from_slice(&msqid.to_ne_bytes());
        // mlen is at most MAX_MTEXT (400), always within i32 range.
        pkt[4..8].copy_from_slice(&i32::try_from(mlen).unwrap_or(400).to_ne_bytes());
        pkt[8..16].copy_from_slice(&msg.mtype.to_ne_bytes());
        pkt[HEADER_SIZE..HEADER_SIZE + mlen].copy_from_slice(&msg.mtext[..mlen]);

        // SAFETY: write_raw is a valid pipe write end in this child process.
        let bfd = unsafe { BorrowedFd::borrow_raw(write_raw) };
        if rustix::io::write(bfd, &pkt).is_err() {
            eprintln!("write to pipe failed");
            break;
        }
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!("Usage: {} msqid...", args[0]);
    }

    let msqids: Vec<libc::c_int> = args[1..]
        .iter()
        .map(|s| s.parse::<i32>().context("msqid"))
        .collect::<Result<_>>()?;

    let (pipe_r, pipe_w) = pipe().context("pipe")?;
    let write_raw = pipe_w.into_raw_fd();
    let read_raw = rustix::fd::AsRawFd::as_raw_fd(&pipe_r);

    for &msqid in &msqids {
        // SAFETY: single-threaded; no mutexes held across fork.
        match unsafe { fork() }.context("fork")? {
            ForkResult::Child => {
                child_monitor(msqid, write_raw);
                // SAFETY: _exit avoids atexit handlers.
                unsafe { libc::_exit(libc::EXIT_FAILURE) };
            }
            ForkResult::Parent { .. } => {}
        }
    }

    // Parent's select loop.
    let stdin_fd = 0i32;
    let nfds = read_raw.max(stdin_fd) + 1;
    let mut buf = [0u8; BUF_SIZE];
    let mut pkt_hdr = [0u8; HEADER_SIZE];

    loop {
        let mut readfds = FdSet::new();
        // SAFETY: these fds are valid and open in the parent.
        let bstdin = unsafe { BorrowedFd::borrow_raw(stdin_fd) };
        let bpipe = unsafe { BorrowedFd::borrow_raw(read_raw) };
        readfds.insert(bstdin);
        readfds.insert(bpipe);

        let ready = select(Some(nfds), Some(&mut readfds), None, None, None).context("select")?;
        if ready == 0 {
            continue;
        }

        // SAFETY: same fds as above.
        let bstdin = unsafe { BorrowedFd::borrow_raw(stdin_fd) };
        let bpipe = unsafe { BorrowedFd::borrow_raw(read_raw) };

        if readfds.contains(bstdin) {
            let n = rustix::io::read(bstdin, &mut buf).context("read stdin")?;
            let text = String::from_utf8_lossy(&buf[..n]);
            print!("Read from terminal: {text}");
            if n > 0 && buf[n - 1] != b'\n' {
                println!();
            }
        }

        if readfds.contains(bpipe) {
            rustix::io::read(bpipe, &mut pkt_hdr).context("read pipe header")?;
            let msqid = i32::from_ne_bytes(pkt_hdr[0..4].try_into().unwrap());
            let mlen =
                i32::from_ne_bytes(pkt_hdr[4..8].try_into().unwrap()).cast_unsigned() as usize;
            let mtype = i64::from_ne_bytes(pkt_hdr[8..16].try_into().unwrap());
            let mut mtext = vec![0u8; mlen];
            rustix::io::read(bpipe, &mut mtext).context("read pipe mtext")?;
            println!(
                "MQ {msqid}: type={mtype} length={mlen} <{}>",
                String::from_utf8_lossy(&mtext)
            );
        }
    }
}
