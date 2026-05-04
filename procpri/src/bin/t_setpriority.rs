//! TLPI §35.1 — Set and retrieve a process's nice value via `setpriority(2)`.
//!
//! The "nice" value (range −20 to +19) biases the CFS scheduler weight: lower
//! values mean more CPU time. `setpriority(2)` can target a single process,
//! all processes in a process group, or all processes owned by a user. Only a
//! privileged process (`CAP_SYS_NICE`) can lower the nice value (increase
//! priority); any process can raise it (lower priority). The corresponding
//! read-back via `getpriority(2)` confirms the kernel accepted the value,
//! which may be clamped to the permitted range.
//!
//! Key syscalls: `setpriority(2)`, `getpriority(2)`.
//!
//! Usage: `t_setpriority {p|g|u} who priority`
//! `p` = process, `g` = process group, `u` = user. `who` 0 = calling entity.
use rustix::process::{
    Pid, Uid, getpriority_pgrp, getpriority_process, getpriority_user, setpriority_pgrp,
    setpriority_process, setpriority_user,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 || !matches!(args[1].as_str(), "p" | "g" | "u") {
        eprintln!(
            "Usage: {} {{p|g|u}} who priority\n    p=process, g=process group, u=user",
            args[0]
        );
        std::process::exit(1);
    }

    let who: u32 = args[2].parse().expect("who");
    let prio: i32 = args[3].parse().expect("priority");

    match args[1].as_str() {
        "p" => {
            let pid = Pid::from_raw(who.cast_signed());
            // `setpriority(PRIO_PROCESS, pid, prio)` — affects one thread group.
            setpriority_process(pid, prio).expect("setpriority");
            let got = getpriority_process(pid).expect("getpriority");
            println!("Nice value = {got}");
        }
        "g" => {
            let pgid = Pid::from_raw(who.cast_signed());
            setpriority_pgrp(pgid, prio).expect("setpriority");
            let got = getpriority_pgrp(pgid).expect("getpriority");
            println!("Nice value = {got}");
        }
        _ => {
            let uid = Uid::from_raw(who);
            setpriority_user(uid, prio).expect("setpriority");
            let got = getpriority_user(uid).expect("getpriority");
            println!("Nice value = {got}");
        }
    }
}
