//! TLPI §35.1 — set and retrieve a process's nice value via `setpriority(2)`.
//!
//! Usage: `t_setpriority {p|g|u} who priority`
//!
//! `p` = process, `g` = process group, `u` = user.
//! `who` 0 means the calling process/group/user.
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
