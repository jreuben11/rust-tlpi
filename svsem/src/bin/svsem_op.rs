//! TLPI §47.2 — Perform operations on a `SysV` semaphore set (`svsem_op`).
//!
//! `semop(2)` atomically applies an array of `sembuf` operations to a set.
//! Each operation specifies semaphore number, adjustment (`sem_op`), and flags.
//! A positive `sem_op` increments (releases); negative waits until the value
//! is ≥ |`sem_op`| then subtracts; zero waits until the semaphore is 0.
//! `SEM_UNDO` causes the kernel to reverse the adjustment on process exit.
//!
//! Usage: `svsem_op <semid> <semnum>{+|-}<value>[u] ...`
//!   e.g. `svsem_op 3 0-1u 1+2`
use anyhow::{Context, Result};

fn parse_op(s: &str) -> Result<libc::sembuf> {
    // Format: <semnum>{+|-}<value>[u]
    let undo = s.ends_with('u');
    let s = if undo { &s[..s.len() - 1] } else { s };
    let (pos, _sign) = s
        .char_indices()
        .find(|(_, c)| *c == '+' || *c == '-')
        .ok_or_else(|| anyhow::anyhow!("missing +/- in op: {s}"))?;
    let sem_num: libc::c_ushort = s[..pos].parse().context("semnum")?;
    let val: libc::c_short = s[pos..].parse().context("semval")?;
    // SEM_UNDO = 0x1000 = 4096 which fits in i16 (max 32767).
    #[allow(clippy::cast_possible_truncation)]
    let sem_flg: libc::c_short = if undo {
        libc::SEM_UNDO as libc::c_short
    } else {
        0
    };
    Ok(libc::sembuf {
        sem_num,
        sem_op: val,
        sem_flg,
    })
}

fn semop_ops(semid: libc::c_int, ops: &mut [libc::sembuf]) -> Result<()> {
    // SAFETY: ops is a valid slice of sembuf; semid identifies the target set.
    let rc = unsafe { libc::semop(semid, ops.as_mut_ptr(), ops.len()) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semop: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        anyhow::bail!("Usage: {} <semid> <semnum>{{+|-}}<val>[u] ...", args[0]);
    }
    let semid: libc::c_int = args[1].parse().context("semid")?;
    let mut ops: Vec<libc::sembuf> = args[2..]
        .iter()
        .map(|s| parse_op(s))
        .collect::<Result<_>>()?;
    semop_ops(semid, &mut ops)?;
    println!("semop completed");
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
    use super::{parse_op, semop_ops};

    fn make_sem(nsems: libc::c_int) -> libc::c_int {
        let id = unsafe { libc::semget(libc::IPC_PRIVATE, nsems, 0o600) };
        assert_ne!(id, -1);
        // Initialize first semaphore to 1 (available).
        unsafe {
            libc::semctl(id, 0, 16 /* SETVAL */, 1 as libc::c_int)
        };
        id
    }

    fn remove_sem(id: libc::c_int) {
        unsafe { libc::semctl(id, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_parse_op_increment() {
        let op = parse_op("0+2").expect("parse");
        assert_eq!(op.sem_num, 0);
        assert_eq!(op.sem_op, 2);
        assert_eq!(op.sem_flg, 0);
    }

    #[test]
    fn test_parse_op_decrement_undo() {
        let op = parse_op("1-1u").expect("parse");
        assert_eq!(op.sem_num, 1);
        assert_eq!(op.sem_op, -1);
        assert_eq!(i32::from(op.sem_flg), libc::SEM_UNDO);
    }

    #[test]
    fn test_parse_op_bad_format() {
        assert!(parse_op("bad").is_err());
    }

    #[test]
    fn test_semop_ops_increment_and_decrement() {
        let id = make_sem(1);
        // Decrement by 1 (value goes from 1 to 0).
        let nowait = libc::c_short::try_from(libc::IPC_NOWAIT).expect("IPC_NOWAIT fits i16");
        let mut ops = [libc::sembuf {
            sem_num: 0,
            sem_op: -1,
            sem_flg: nowait,
        }];
        semop_ops(id, &mut ops).expect("semop decrement");
        // Increment back to 1.
        let mut ops2 = [libc::sembuf {
            sem_num: 0,
            sem_op: 1,
            sem_flg: 0,
        }];
        semop_ops(id, &mut ops2).expect("semop increment");
        remove_sem(id);
    }
}
