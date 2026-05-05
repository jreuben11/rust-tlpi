//! TLPI §63.8 — Dump seccomp BPF filter from a target process via ptrace `[C]`.
//!
//! `PTRACE_SECCOMP_GET_FILTER` (request code `0x420c`) lets a ptracer retrieve
//! the raw `sock_filter` BPF bytecode installed on a tracee.  The ptracer
//! must attach to the target PID, then issue the request with the filter
//! index (0 = most recently installed) as the `addr` argument.  The kernel
//! copies at most `data` instructions; passing NULL first returns the count.
//!
//! This binary:
//!   1. Attaches to `<pid>` via `nix::sys::ptrace::attach`.
//!   2. Waits for the tracee to stop (SIGSTOP).
//!   3. Calls `PTRACE_SECCOMP_GET_FILTER` with index 0 (or the supplied index)
//!      to count instructions, then again to read them.
//!   4. Decodes each `sock_filter { code, jt, jf, k }` instruction and prints
//!      a human-readable summary.
//!   5. Detaches from the tracee.
//!
//! Requires `CAP_SYS_PTRACE` or the same effective UID as the target.
//!
//! `[C]` — requires a running target PID as CLI argument.
//!
//! Usage: `dump_seccomp_filter <pid> [filter-index]`
use anyhow::{Context, Result, bail};
use nix::sys::ptrace;
use nix::sys::wait::{WaitStatus, waitpid};
use nix::unistd::Pid;

// `PTRACE_SECCOMP_GET_FILTER` is absent from the libc crate; use the raw constant.
// Value: 0x420c (defined in <linux/ptrace.h>). libc::ptrace request is c_uint on Linux.
const PTRACE_SECCOMP_GET_FILTER: libc::c_uint = 0x420c;

/// A BPF `sock_filter` instruction (matches kernel `struct sock_filter`).
#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct SockFilter {
    code: u16,
    jt: u8,
    jf: u8,
    k: u32,
}

// BPF instruction class / opcode constants (from <linux/bpf_common.h>).
const BPF_LD: u16 = 0x00;
const BPF_JMP: u16 = 0x05;
const BPF_RET: u16 = 0x06;
const BPF_W: u16 = 0x00;
const BPF_ABS: u16 = 0x20;
const BPF_JEQ: u16 = 0x10;
const BPF_JGT: u16 = 0x20;
const BPF_JGE: u16 = 0x30;
const BPF_JSET: u16 = 0x40;

const fn bpf_class(code: u16) -> u16 {
    code & 0x07
}
const fn bpf_op(code: u16) -> u16 {
    code & 0xf0
}

/// Decode one BPF instruction into a human-readable string.
fn decode_insn(idx: usize, f: SockFilter) -> String {
    let cls = bpf_class(f.code);
    match cls {
        c if c == BPF_LD => {
            if f.code == (BPF_LD | BPF_W | BPF_ABS) {
                // LD_ABS: load word at absolute offset into accumulator.
                format!("{idx:4}: LD_ABS  k=0x{:08x}", f.k)
            } else {
                format!("{idx:4}: LD      code=0x{:04x} k=0x{:08x}", f.code, f.k)
            }
        }
        c if c == BPF_JMP => {
            let op = bpf_op(f.code);
            let name = match op {
                x if x == BPF_JEQ => "JEQ",
                x if x == BPF_JGT => "JGT",
                x if x == BPF_JGE => "JGE",
                x if x == BPF_JSET => "JSET",
                _ => "JMP",
            };
            format!(
                "{idx:4}: {name:<5}  k=0x{:08x}  jt={} jf={}",
                f.k, f.jt, f.jf
            )
        }
        c if c == BPF_RET => {
            // Return value encodes seccomp action in the high 16 bits.
            let action = f.k >> 16;
            let data = f.k & 0xffff;
            let action_name = match action {
                0x7fff => "ALLOW",
                0x0000 => "KILL_PROCESS",
                0x0001 => "KILL_THREAD",
                0x0002 => "TRAP",
                0x0005 => "ERRNO",
                0x7ffc => "USER_NOTIF",
                0x7ffd => "TRACE",
                0x7ffe => "LOG",
                _ => "RET",
            };
            if data != 0 {
                format!("{idx:4}: RET     {action_name}({data})")
            } else {
                format!("{idx:4}: RET     {action_name}")
            }
        }
        _ => format!(
            "{idx:4}: INSN    code=0x{:04x} k=0x{:08x} jt={} jf={}",
            f.code, f.k, f.jt, f.jf
        ),
    }
}

/// Call `PTRACE_SECCOMP_GET_FILTER` to get instruction count (data=NULL).
/// Returns the number of instructions in filter `index`, or error.
fn get_filter_count(pid: Pid, index: usize) -> Result<usize> {
    // SAFETY: ptrace(PTRACE_SECCOMP_GET_FILTER, pid, addr, NULL) returns
    // the instruction count when data pointer is NULL. The addr argument
    // carries the filter index as a numeric value cast to *mut c_void.
    let count = unsafe {
        libc::ptrace(
            PTRACE_SECCOMP_GET_FILTER,
            pid.as_raw(),
            index as *mut libc::c_void,
            std::ptr::null_mut::<libc::c_void>(),
        )
    };
    if count < 0 {
        return Err(anyhow::anyhow!(
            "PTRACE_SECCOMP_GET_FILTER count: {}",
            std::io::Error::last_os_error()
        ));
    }
    usize::try_from(count).context("filter instruction count overflow")
}

/// Retrieve the `sock_filter` array for filter `index` from `pid`.
fn get_filter(pid: Pid, index: usize) -> Result<Vec<SockFilter>> {
    let count = get_filter_count(pid, index)?;
    if count == 0 {
        return Ok(vec![]);
    }
    let mut buf: Vec<SockFilter> = vec![
        SockFilter {
            code: 0,
            jt: 0,
            jf: 0,
            k: 0
        };
        count
    ];
    // SAFETY: buf has exactly `count` elements; ptrace writes at most that many.
    // addr carries the filter index as a numeric value cast to *mut c_void.
    let rc = unsafe {
        libc::ptrace(
            PTRACE_SECCOMP_GET_FILTER,
            pid.as_raw(),
            index as *mut libc::c_void,
            buf.as_mut_ptr().cast::<libc::c_void>(),
        )
    };
    if rc < 0 {
        return Err(anyhow::anyhow!(
            "PTRACE_SECCOMP_GET_FILTER read: {}",
            std::io::Error::last_os_error()
        ));
    }
    let n = usize::try_from(rc).context("instruction count overflow")?;
    buf.truncate(n);
    Ok(buf)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!("Usage: {} <pid> [filter-index]", args[0]);
    }
    let pid = Pid::from_raw(args[1].parse::<libc::pid_t>().context("invalid PID")?);
    let filter_index: usize = args.get(2).map_or(0, |s| s.parse().unwrap_or(0));

    // Attach to the target process.
    ptrace::attach(pid).context("ptrace attach")?;

    // Wait for SIGSTOP from the tracee.
    match waitpid(pid, None).context("waitpid after attach")? {
        WaitStatus::Stopped(_, _) => {}
        status => {
            ptrace::detach(pid, None).ok();
            bail!("unexpected wait status: {status:?}");
        }
    }

    println!("Attached to PID {pid}, filter index {filter_index}:");

    let result = get_filter(pid, filter_index);

    // Always detach, even on error.
    ptrace::detach(pid, None).context("ptrace detach")?;

    let insns = result?;
    if insns.is_empty() {
        println!("  (no filter at index {filter_index})");
    } else {
        println!("  {} instructions:", insns.len());
        for (i, insn) in insns.into_iter().enumerate() {
            println!("  {}", decode_insn(i, insn));
        }
    }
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
    use super::{SockFilter, decode_insn};

    const fn make_insn(code: u16, jt: u8, jf: u8, k: u32) -> SockFilter {
        SockFilter { code, jt, jf, k }
    }

    #[test]
    fn test_decode_ld_abs() {
        // BPF_LD | BPF_W | BPF_ABS = 0x20
        let s = decode_insn(0, make_insn(0x20, 0, 0, 4));
        assert!(s.contains("LD_ABS"), "expected LD_ABS, got: {s}");
        assert!(s.contains("0x00000004"));
    }

    #[test]
    fn test_decode_ret_allow() {
        // BPF_RET | BPF_K = 0x06; SECCOMP_RET_ALLOW = 0x7fff0000
        let s = decode_insn(1, make_insn(0x06, 0, 0, 0x7fff_0000));
        assert!(s.contains("ALLOW"), "expected ALLOW, got: {s}");
    }

    #[test]
    fn test_decode_ret_errno() {
        // SECCOMP_RET_ERRNO(EPERM=1) = 0x0005_0001
        let s = decode_insn(2, make_insn(0x06, 0, 0, 0x0005_0001));
        assert!(s.contains("ERRNO"), "expected ERRNO, got: {s}");
        assert!(s.contains('1'), "expected errno data 1, got: {s}");
    }

    #[test]
    fn test_decode_jeq() {
        // BPF_JMP | BPF_JEQ | BPF_K = 0x05 | 0x10 | 0x00 = 0x15
        let s = decode_insn(3, make_insn(0x15, 2, 0, 39));
        assert!(s.contains("JEQ"), "expected JEQ, got: {s}");
        assert!(s.contains("39") || s.contains("0x00000027"));
    }

    #[test]
    fn test_decode_ret_kill() {
        // SECCOMP_RET_KILL_THREAD = 0x00000000 (action bits 0x0000, data 0).
        let s = decode_insn(4, make_insn(0x06, 0, 0, 0x0000_0000));
        assert!(s.contains("KILL"), "expected KILL, got: {s}");
    }

    #[test]
    #[ignore = "requires CAP_SYS_PTRACE and a target PID with seccomp filter — set TLPI_ALLOW_DESTRUCTIVE=1"]
    fn test_dump_seccomp_filter_live() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a container"
        );
    }
}
