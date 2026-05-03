//! TLPI §35.2 — set scheduling policy and priority for given PIDs.
//!
//! Usage: `sched_set policy priority [pid...]`
//!
//! Policy: `r`=`SCHED_RR`, `f`=`SCHED_FIFO`, `b`=`SCHED_BATCH`, `i`=`SCHED_IDLE`, `o`=`SCHED_OTHER`.
//! PID 0 means the calling process.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 || !matches!(args[1].as_str(), "r" | "f" | "b" | "i" | "o") {
        eprintln!(
            "Usage: {} policy priority [pid...]\n    policy: r=RR, f=FIFO, b=BATCH, i=IDLE, o=OTHER",
            args[0]
        );
        std::process::exit(1);
    }

    let pol = match args[1].as_str() {
        "r" => libc::SCHED_RR,
        "f" => libc::SCHED_FIFO,
        "b" => libc::SCHED_BATCH,
        "i" => libc::SCHED_IDLE,
        _ => libc::SCHED_OTHER,
    };
    let priority: libc::c_int = args[2].parse().expect("priority");
    let sp = libc::sched_param {
        sched_priority: priority,
    };

    // If no PIDs given, apply to calling process (pid 0).
    let pids: Vec<libc::pid_t> = if args.len() > 3 {
        args[3..].iter().map(|a| a.parse().expect("pid")).collect()
    } else {
        vec![0]
    };

    for pid in pids {
        // SAFETY: sp is fully initialised; sched_setscheduler is safe to call.
        let rc = unsafe { libc::sched_setscheduler(pid, pol, &raw const sp) };
        if rc == -1 {
            eprintln!(
                "sched_setscheduler({pid}): {}",
                std::io::Error::last_os_error()
            );
        }
    }
}
