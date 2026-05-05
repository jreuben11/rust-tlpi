//! TLPI §63 exercise — `select(2)` on `SysV` message queues via child/pipe bridge.
//!
//! `SysV` message queues (`msgget`/`msgsnd`/`msgrcv`) are not file descriptors, so they
//! cannot be monitored directly by `select`, `poll`, or `epoll`. The classic workaround
//! is a per-queue child process that blocks on `msgrcv` and forwards each received
//! message over a pipe. The parent then uses `select` on the pipe's read end alongside
//! stdin, allowing it to react to either terminal input or arriving queue messages
//! without busy-waiting. This pattern generalises to any kernel object that lacks an
//! fd-based interface (`SysV` semaphores, `SysV` shared memory, etc.).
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
// Fixed-width header lets the parent read a predictable number of bytes first.
const HEADER_SIZE: usize = 16; // 4+4+8

#[repr(C)]
struct MsgBuf {
    // mtype must be first and must be > 0; the kernel uses it for message selection.
    mtype: libc::c_long,
    mtext: [u8; MAX_MTEXT],
}

/// Build a fixed-header + variable-body packet for the parent to parse.
/// Layout: `[msqid:i32][mlen:i32][mtype:i64][mtext:mlen bytes]`
fn build_packet(msqid: libc::c_int, mtype: libc::c_long, mtext: &[u8]) -> Vec<u8> {
    let mlen = mtext.len();
    let mut pkt = vec![0u8; HEADER_SIZE + mlen];
    pkt[0..4].copy_from_slice(&msqid.to_ne_bytes());
    // mlen is at most MAX_MTEXT (400), fits in i32.
    pkt[4..8].copy_from_slice(&i32::try_from(mlen).unwrap_or(400).to_ne_bytes());
    pkt[8..16].copy_from_slice(&mtype.to_ne_bytes());
    pkt[HEADER_SIZE..HEADER_SIZE + mlen].copy_from_slice(mtext);
    pkt
}

fn child_monitor(msqid: libc::c_int, write_raw: i32) {
    let mut msg: MaybeUninit<MsgBuf> = MaybeUninit::uninit();
    loop {
        // msgrcv(2) blocks until a message is available in the queue. mtype=0 means
        // "accept any message type" (FIFO order). The return value is the payload length.
        // SAFETY: msgrcv fills msg in place; MsgBuf has no padding issues.
        let msg_len = unsafe { libc::msgrcv(msqid, msg.as_mut_ptr().cast(), MAX_MTEXT, 0, 0) };
        if msg_len < 0 {
            eprintln!("msgrcv: {}", std::io::Error::last_os_error());
            break;
        }
        // SAFETY: msgrcv initialised msg_len bytes of mtext and mtype.
        let msg = unsafe { msg.assume_init_ref() };
        let mlen = msg_len.cast_unsigned();

        // Serialise the message into a length-prefixed packet for the parent.
        let pkt = build_packet(msqid, msg.mtype, &msg.mtext[..mlen]);

        // A single write of up to PIPE_BUF bytes is atomic; our max packet is
        // HEADER_SIZE + MAX_MTEXT = 416 bytes < 4096, so no interleaving can occur.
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

    // One shared pipe for all children → parent; all children write, parent reads.
    let (pipe_r, pipe_w) = pipe().context("pipe")?;
    // Convert to raw so the raw fd number can be passed into child processes after fork.
    let write_raw = pipe_w.into_raw_fd();
    let read_raw = rustix::fd::AsRawFd::as_raw_fd(&pipe_r);

    for &msqid in &msqids {
        // Each child owns one message queue and acts as a blocking bridge to the pipe.
        // SAFETY: single-threaded; no mutexes held across fork.
        match unsafe { fork() }.context("fork")? {
            ForkResult::Child => {
                child_monitor(msqid, write_raw);
                // _exit avoids running atexit handlers (e.g. flushing stdio) twice.
                // SAFETY: _exit avoids atexit handlers.
                unsafe { libc::_exit(libc::EXIT_FAILURE) };
            }
            ForkResult::Parent { .. } => {}
        }
    }

    // Parent's select loop: monitor stdin for user input and the pipe for queue messages.
    let stdin_fd = 0i32;
    // nfds must be max(fd)+1; select scans bits 0..nfds-1 in each fd_set.
    let nfds = read_raw.max(stdin_fd) + 1;
    let mut buf = [0u8; BUF_SIZE];
    let mut pkt_hdr = [0u8; HEADER_SIZE];

    loop {
        // FdSet must be rebuilt on every iteration because select modifies it in place
        // to indicate which fds are ready (cleared bits = not ready after the call).
        let mut readfds = FdSet::new();
        // SAFETY: these fds are valid and open in the parent.
        let bstdin = unsafe { BorrowedFd::borrow_raw(stdin_fd) };
        let bpipe = unsafe { BorrowedFd::borrow_raw(read_raw) };
        readfds.insert(bstdin);
        readfds.insert(bpipe);

        // No timeout: block until stdin or the pipe becomes readable.
        let ready = select(Some(nfds), Some(&mut readfds), None, None, None).context("select")?;
        if ready == 0 {
            continue;
        }

        // Re-borrow after select because the borrow checker requires fresh borrows
        // after the mutable borrow of readfds was passed to select.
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
            // Read the fixed-size header first to learn the variable-length body size.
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

#[cfg(test)]
mod tests {
    use super::{HEADER_SIZE, build_packet};

    #[test]
    fn test_build_packet_size() {
        let pkt = build_packet(42, 1, b"hello");
        assert_eq!(pkt.len(), HEADER_SIZE + 5);
    }

    #[test]
    fn test_build_packet_msqid_field() {
        let pkt = build_packet(99, 7, b"");
        let msqid = i32::from_ne_bytes(pkt[0..4].try_into().unwrap());
        assert_eq!(msqid, 99);
    }

    #[test]
    fn test_build_packet_mlen_field() {
        let pkt = build_packet(1, 2, b"abcde");
        let mlen = i32::from_ne_bytes(pkt[4..8].try_into().unwrap());
        assert_eq!(mlen, 5);
    }

    #[test]
    fn test_build_packet_mtype_field() {
        let pkt = build_packet(1, 42, b"x");
        let mtype = i64::from_ne_bytes(pkt[8..16].try_into().unwrap());
        assert_eq!(mtype, 42);
    }

    #[test]
    fn test_build_packet_mtext_body() {
        let pkt = build_packet(1, 1, b"hello");
        assert_eq!(&pkt[HEADER_SIZE..], b"hello");
    }

    #[test]
    fn test_build_packet_empty_mtext() {
        let pkt = build_packet(5, 3, b"");
        assert_eq!(pkt.len(), HEADER_SIZE);
        let mlen = i32::from_ne_bytes(pkt[4..8].try_into().unwrap());
        assert_eq!(mlen, 0);
    }
}
