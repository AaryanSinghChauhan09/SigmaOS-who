// SPDX-License-Identifier: GPL-3.0-or-later
//! Faithful port of GNU coreutils `who` (src/who.c + lib/readutmp.c):
//! glibc `struct utmp` record parsing (384-byte records), the
//! desirable_utmp_entry option filter (BOOT_TIME/USER_PROCESS/
//! CHECK_PIDS), the Linux boot-time fixups (Raspbian runlevel_ts copy,
//! Alpine /proc/stat btime fallback), and the print_line column model.

use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

// ut_type values (glibc bits/utmp.h)
pub const EMPTY: i16 = 0;
pub const RUN_LVL: i16 = 1;
pub const BOOT_TIME: i16 = 2;
pub const NEW_TIME: i16 = 3;
pub const OLD_TIME: i16 = 4;
pub const INIT_PROCESS: i16 = 5;
pub const LOGIN_PROCESS: i16 = 6;
pub const USER_PROCESS: i16 = 7;
pub const DEAD_PROCESS: i16 = 8;

pub const UTMP_FILE: &str = "/var/run/utmp";
pub const WTMP_FILE: &str = "/var/log/wtmp";

pub const IDLESTR_LEN: usize = 6;

/// One parsed utmp record (fields who.c consumes).
#[derive(Debug, Clone)]
pub struct UtEntry {
    pub ut_type: i16,
    pub pid: i32,
    pub line: String,
    pub id: String,
    pub user: String,
    pub host: String,
    pub e_term: i16,
    pub e_exit: i16,
    pub tv_sec: i64,
}

fn cstr_at(rec: &[u8], off: usize, len: usize) -> String {
    let end = rec[off..off + len]
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(len);
    String::from_utf8_lossy(&rec[off..off + end]).into_owned()
}

fn i16le(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}
fn i32le(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn is_user_process(e: &UtEntry) -> bool {
    !e.user.is_empty() && e.ut_type == USER_PROCESS
}

/// Copy of extract_trimmed_name: ut_user with trailing spaces removed.
pub fn extract_trimmed_name(e: &UtEntry) -> String {
    e.user.trim_end_matches(' ').to_string()
}

/// Parse a utmp-format file into raw records (no filtering).
fn parse_utmp_file(path: &str) -> io::Result<Vec<UtEntry>> {
    let data = fs::read(path)?;
    const REC: usize = 384;
    let mut out = Vec::new();
    for rec in data.chunks(REC) {
        if rec.len() < REC {
            break;
        }
        out.push(UtEntry {
            ut_type: i16le(rec, 0),
            pid: i32le(rec, 4),
            line: cstr_at(rec, 8, 32),
            id: cstr_at(rec, 40, 4),
            user: cstr_at(rec, 44, 32),
            host: cstr_at(rec, 76, 256),
            e_term: i16le(rec, 332),
            e_exit: i16le(rec, 334),
            tv_sec: i32le(rec, 340) as i64,
        });
    }
    Ok(out)
}

/// kill(pid, 0) ESRCH check without unsafe: /proc/<pid> existence mirrors
/// the "no such process" case; EPERM (other users' procs) keeps the entry,
/// matching desirable_utmp_entry which only drops on ESRCH.
fn pid_alive(pid: i32) -> bool {
    if pid <= 0 {
        return true;
    }
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Read utmp entries applying read_utmp's option filter, including the
/// Linux-only boot-time fixups from read_utmp_from_file.
pub fn read_utmp(path: &str, check_pids: bool, user_process_only: bool) -> Vec<UtEntry> {
    let file_is_utmp = path == UTMP_FILE;
    let mut entries = match parse_utmp_file(path) {
        Ok(v) => v,
        // glibc getutent fails silently on unreadable files: who prints
        // nothing and exits 0.
        Err(_) => return Vec::new(),
    };

    // Raspbian workaround state: timestamp of the "runlevel" entry.
    let mut runlevel_ts: i64 = 0;
    if file_is_utmp {
        for e in &entries {
            if e.user == "runlevel" && e.line == "~" {
                runlevel_ts = e.tv_sec;
            }
        }
    }

    // desirable_utmp_entry filter.
    entries.retain(|e| {
        if user_process_only && !is_user_process(e) {
            return false;
        }
        if check_pids && is_user_process(e) && e.pid > 0 && !pid_alive(e.pid) {
            return false;
        }
        true
    });

    if file_is_utmp && !user_process_only {
        // Copy runlevel timestamp onto a bogus-epoch BOOT_TIME entry.
        for e in entries.iter_mut() {
            if e.ut_type == BOOT_TIME {
                if e.tv_sec <= 60 && runlevel_ts != 0 {
                    e.tv_sec = runlevel_ts;
                }
                break;
            }
        }
        // Alpine fallback: synthesize a BOOT_TIME entry from /proc/stat btime.
        if !entries.iter().any(|e| e.ut_type == BOOT_TIME) {
            if let Some(btime) = proc_stat_btime() {
                entries.push(UtEntry {
                    ut_type: BOOT_TIME,
                    pid: 0,
                    line: "~".into(),
                    id: String::new(),
                    user: "reboot".into(),
                    host: String::new(),
                    e_term: 0,
                    e_exit: 0,
                    tv_sec: btime,
                });
            }
        }
    }
    entries
}

fn proc_stat_btime() -> Option<i64> {
    let s = fs::read_to_string("/proc/stat").ok()?;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("btime ") {
            return rest.trim().parse().ok();
        }
    }
    None
}

// ---- locale / time ----

/// hard_locale(LC_TIME): true when the LC_TIME locale is not "C"/"POSIX".
pub fn hard_time_locale() -> bool {
    unsafe {
        let p = libc::setlocale(libc::LC_TIME, std::ptr::null());
        if p.is_null() {
            return false;
        }
        let s = std::ffi::CStr::from_ptr(p).to_string_lossy();
        s != "C" && s != "POSIX"
    }
}

/// strftime via libc for the two GNU time formats (locale-aware %b).
pub fn time_string(tv_sec: i64, hard: bool) -> String {
    let fmt = if hard {
        "%Y-%m-%d %H:%M"
    } else {
        "%b %e %H:%M"
    };
    unsafe {
        let t = tv_sec as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return tv_sec.to_string();
        }
        let mut buf = [0i8; 128];
        let cf = CString::new(fmt).unwrap();
        let n = libc::strftime(
            buf.as_mut_ptr(),
            buf.len(),
            cf.as_ptr(),
            &tm as *const libc::tm,
        );
        if n == 0 {
            return tv_sec.to_string();
        }
        std::ffi::CStr::from_ptr(buf.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}

pub fn time_format_width(hard: bool) -> usize {
    if hard {
        16
    } else {
        12
    }
}

// ---- tty / idle ----

/// ttyname(STDIN) with "/dev/" stripped, like scan_entries' my_line_only.
pub fn stdin_tty_line() -> Option<String> {
    let p = Path::new("/proc/self/fd/0");
    let target = fs::read_link(p).ok()?;
    let s = target.to_string_lossy().into_owned();
    Some(s.strip_prefix("/dev/").unwrap_or(&s).to_string())
}

/// is_tty_writable: group must be TTY_GROUP_NAME ("tty") and S_IWGRP set.
pub fn tty_writable(path: &Path) -> Option<bool> {
    let md = fs::metadata(path).ok()?;
    let tty_gid = tty_group_gid()?;
    Some(md.gid() == tty_gid && md.mode() & 0o020 != 0)
}

fn tty_group_gid() -> Option<u32> {
    let data = fs::read_to_string("/etc/group").ok()?;
    for line in data.lines() {
        let mut it = line.split(':');
        if it.next() == Some("tty") {
            if let Some(gid) = it.nth(1).and_then(|s| s.parse().ok()) {
                return Some(gid);
            }
        }
    }
    None
}

/// stat the tty device for a ut_line; returns (mesg_char, atime).
/// `line` is the raw ut_line; the device name starts after the first space.
pub fn tty_stat(line: &str) -> (char, i64) {
    let stripped = match line.find(' ') {
        Some(i) => &line[i + 1..],
        None => line,
    };
    let dev_path = if stripped.starts_with('/') {
        stripped.to_string()
    } else {
        format!("/dev/{stripped}")
    };
    let p = Path::new(&dev_path);
    match fs::metadata(p) {
        Ok(md) => {
            let mesg = match tty_writable(p) {
                Some(true) => '+',
                _ => '-',
            };
            (mesg, md.atime())
        }
        Err(_) => ('?', 0),
    }
}

/// idle_string: "  .  " under a minute, "HH:MM" under a day, else " old ".
pub fn idle_string(when: i64, boottime: i64, now: i64) -> String {
    let seconds_idle = now - when;
    if boottime < when && when <= now && (0..24 * 60 * 60).contains(&seconds_idle) {
        if seconds_idle < 60 {
            "  .  ".to_string()
        } else {
            format!(
                "{:02}:{:02}",
                seconds_idle / 3600,
                (seconds_idle % 3600) / 60
            )
        }
    } else {
        " old ".to_string()
    }
}

// ---- host canonicalization (--lookup) ----

/// canon_host_r: getaddrinfo(AI_CANONNAME) -> ai_canonname or host.
pub fn canon_host(host: &str) -> Option<String> {
    unsafe {
        let c_host = CString::new(host).ok()?;
        let mut hints: libc::addrinfo = std::mem::zeroed();
        hints.ai_flags = libc::AI_CANONNAME;
        let mut res: *mut libc::addrinfo = std::ptr::null_mut();
        let status = libc::getaddrinfo(c_host.as_ptr(), std::ptr::null(), &hints, &mut res);
        if status != 0 || res.is_null() {
            return None;
        }
        let canon = (*res).ai_canonname;
        let out = if canon.is_null() {
            Some(host.to_string())
        } else {
            Some(
                std::ffi::CStr::from_ptr(canon)
                    .to_string_lossy()
                    .into_owned(),
            )
        };
        libc::freeaddrinfo(res);
        out
    }
}

/// print_user's hoststr construction: "(host)" or "(host:display)".
pub fn host_string(ut_host: &str, do_lookup: bool) -> String {
    if ut_host.is_empty() {
        return String::new();
    }
    let (host_part, display) = match ut_host.find(':') {
        Some(i) => (&ut_host[..i], Some(&ut_host[i + 1..])),
        None => (ut_host, None),
    };
    let host = if !host_part.is_empty() && do_lookup {
        canon_host(host_part).unwrap_or_else(|| host_part.to_string())
    } else {
        host_part.to_string()
    };
    match display {
        Some(d) => format!("({host}:{d})"),
        None => format!("({host})"),
    }
}

// ---- print_line ----

/// who.c print_line: fixed-width columns, trailing spaces stripped.
#[allow(clippy::too_many_arguments)]
pub fn print_line(
    user: &str,
    state: char,
    line: &str,
    time_str: &str,
    idle: &str,
    pid: &str,
    comment: &str,
    exitstr: &str,
    include_mesg: bool,
    include_idle: bool,
    short_output: bool,
    time_width: usize,
    include_exit: bool,
) {
    let mut buf = String::new();
    buf.push_str(&format!("{user:<8}"));
    if include_mesg {
        buf.push(' ');
        buf.push(state);
    }
    buf.push_str(&format!(" {line:<12}"));
    buf.push_str(&format!(" {time_str:<width$}", width = time_width));
    if include_idle && !short_output {
        buf.push_str(&format!(" {idle:<6}"));
    }
    if !short_output {
        buf.push_str(&format!(" {pid:>10}"));
    }
    buf.push_str(&format!(" {comment:<8}"));
    if include_exit {
        buf.push_str(&format!(" {exitstr:<12}"));
    }
    let trimmed = buf.trim_end_matches(' ');
    println!("{trimmed}");
}

/// Whether LC_MESSAGES resolves to an English locale. GNU suppresses
/// the --help "Report any translation bugs" line for en_* locales only.
/// Uses `locale` so invalid locale names fall back to "C" exactly like
/// setlocale(LC_ALL, "").
pub fn lc_messages_is_en() -> bool {
    use std::sync::OnceLock;
    static EN: OnceLock<bool> = OnceLock::new();
    *EN.get_or_init(|| {
        let Ok(out) = std::process::Command::new("locale")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        s.lines().any(|l| {
            l.strip_prefix("LC_MESSAGES=")
                .map(|v| v.trim().trim_matches('"').starts_with("en_"))
                .unwrap_or(false)
        })
    })
}
