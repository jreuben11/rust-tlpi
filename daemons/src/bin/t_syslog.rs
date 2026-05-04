//! TLPI §37.5 — `openlog`/`syslog`/`closelog` (`t_syslog`, TLPI §37.5).
//!
//! The syslog API provides a structured way for daemons to log messages to the system
//! logger (traditionally `syslogd`, now usually `journald` on systemd systems). Unlike
//! writing to a file, syslog routes messages based on facility (`LOG_USER`, `LOG_DAEMON`,
//! `LOG_AUTH`, etc.) and priority (`LOG_EMERG` through `LOG_DEBUG`), letting administrators
//! configure log destinations without touching the application. `openlog(3)` is optional
//! but sets a persistent identifier and flags so every subsequent `syslog(3)` call
//! prepends the ident and PID to the log entry. `LOG_CONS` falls back to the system
//! console if the syslog socket is unavailable (useful during early boot).
//!
//! Usage: `t_syslog [message]`

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let msg = args.get(1).map_or("hello from t_syslog", String::as_str);

    let ident = std::ffi::CString::new("t_syslog").unwrap();
    // openlog(3): connects to the syslog socket and sets options for all future
    // syslog() calls. LOG_PID appends "[PID]" to each message. LOG_CONS writes
    // to /dev/console if the syslog daemon is not listening.
    // SAFETY: ident lives for the duration of openlog/closelog.
    unsafe {
        libc::openlog(
            ident.as_ptr(),
            libc::LOG_PID | libc::LOG_CONS,
            // LOG_USER is the catch-all facility for user-space programs.
            // Daemons typically use LOG_DAEMON; security events use LOG_AUTH.
            libc::LOG_USER,
        );
    }

    let cmsg = std::ffi::CString::new(msg).unwrap();
    // Use a literal "%s" format string to avoid any format-string injection risk
    // when msg comes from untrusted input (syslog interprets % as printf directives).
    let fmt = std::ffi::CString::new("%s").unwrap();
    // LOG_INFO is for normal but significant events. Other useful levels:
    // LOG_ERR (errors), LOG_WARNING (warnings), LOG_DEBUG (debugging detail).
    // SAFETY: fmt is a valid format string; cmsg is a valid C string arg.
    unsafe {
        libc::syslog(libc::LOG_INFO, fmt.as_ptr(), cmsg.as_ptr());
    }
    println!("Logged to syslog: {msg}");

    // closelog(3): closes the syslog socket. Optional — the libc closes it on exit —
    // but good practice in long-running programs to free the fd.
    // SAFETY: closelog is safe to call after openlog.
    unsafe { libc::closelog() };
}
