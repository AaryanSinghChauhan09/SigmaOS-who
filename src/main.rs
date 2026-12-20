// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI for the SigmaOS `who` port — faithful to GNU coreutils who:
//! getopt_long("abdlmpqrstuwHT") with permutation, the -a option bundle,
//! my_line_only for `-m`/`who am i`, short_list (-q), and GNU 9.4
//! help/version/diagnostic texts.

use sigmaos_who::*;
use std::ffi::OsString;
use std::process::ExitCode;

const OPTSTRING: &str = "abdlmpqrstuwHT";

struct LongOpt {
    name: &'static str,
    val: i32,
}

// longopts[] from who.c plus the implicit help/version entries.
const LOOKUP: i32 = 1000;
const HELP_OPT: i32 = 1001;
const VERSION_OPT: i32 = 1002;
const LONGOPTS: &[LongOpt] = &[
    LongOpt {
        name: "all",
        val: 'a' as i32,
    },
    LongOpt {
        name: "boot",
        val: 'b' as i32,
    },
    LongOpt {
        name: "count",
        val: 'q' as i32,
    },
    LongOpt {
        name: "dead",
        val: 'd' as i32,
    },
    LongOpt {
        name: "heading",
        val: 'H' as i32,
    },
    LongOpt {
        name: "login",
        val: 'l' as i32,
    },
    LongOpt {
        name: "lookup",
        val: LOOKUP,
    },
    LongOpt {
        name: "message",
        val: 'T' as i32,
    },
    LongOpt {
        name: "mesg",
        val: 'T' as i32,
    },
    LongOpt {
        name: "process",
        val: 'p' as i32,
    },
    LongOpt {
        name: "runlevel",
        val: 'r' as i32,
    },
    LongOpt {
        name: "short",
        val: 's' as i32,
    },
    LongOpt {
        name: "time",
        val: 't' as i32,
    },
    LongOpt {
        name: "users",
        val: 'u' as i32,
    },
    LongOpt {
        name: "writable",
        val: 'T' as i32,
    },
    LongOpt {
        name: "help",
        val: HELP_OPT,
    },
    LongOpt {
        name: "version",
        val: VERSION_OPT,
    },
];

#[derive(Default)]
struct Opts {
    do_lookup: bool,
    short_list: bool,
    short_output: bool,
    include_idle: bool,
    include_heading: bool,
    include_mesg: bool,
    include_exit: bool,
    need_boottime: bool,
    need_deadprocs: bool,
    need_login: bool,
    need_initspawn: bool,
    need_clockchange: bool,
    need_runlevel: bool,
    need_users: bool,
    my_line_only: bool,
    assumptions: bool,
}

fn prog() -> String {
    std::env::args_os()
        .next()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "who".into())
}

fn usage(status: i32) -> ! {
    if status != 0 {
        eprintln!("Try '{} --help' for more information.", prog());
    } else {
        print!("{}", help_text());
    }
    std::process::exit(status);
}

fn help_text() -> String {
    with_translation_note_string(format!(
        concat!(
            "Usage: {} [OPTION]... [ FILE | ARG1 ARG2 ]\n",
            "Print information about users who are currently logged in.\n",
            "\n",
            "  -a, --all         same as -b -d --login -p -r -t -T -u\n",
            "  -b, --boot        time of last system boot\n",
            "  -d, --dead        print dead processes\n",
            "  -H, --heading     print line of column headings\n",
            "  -l, --login       print system login processes\n",
            "      --lookup      attempt to canonicalize hostnames via DNS\n",
            "  -m                only hostname and user associated with stdin\n",
            "  -p, --process     print active processes spawned by init\n",
            "  -q, --count       all login names and number of users logged on\n",
            "  -r, --runlevel    print current runlevel\n",
            "  -s, --short       print only name, line, and time (default)\n",
            "  -t, --time        print last system clock change\n",
            "  -T, -w, --mesg    add user's message status as +, - or ?\n",
            "  -u, --users       list users logged in\n",
            "      --message     same as -T\n",
            "      --writable    same as -T\n",
            "      --help        display this help and exit\n",
            "      --version     output version information and exit\n",
            "\n",
            "If FILE is not specified, use {}.  {} as FILE is common.\n",
            "If ARG1 ARG2 given, -m presumed: 'am i' or 'mom likes' are usual.\n",
            "\n",
            "GNU coreutils online help: <https://www.gnu.org/software/coreutils/>\n",
            "Full documentation <https://www.gnu.org/software/coreutils/who>\n",
            "or available locally via: info '(coreutils) who invocation'\n",
        ),
        prog(),
        UTMP_FILE,
        WTMP_FILE
    ))
}

/// emit_ancillary_info translation-bugs note placement.
fn with_translation_note_string(mut s: String) -> String {
    if !sigmaos_who::lc_messages_is_en() {
        if let Some(i) = s.find("\nFull documentation") {
            let tail = s.split_off(i + 1);
            s.push_str("Report any translation bugs to <https://translationproject.org/team/>\n");
            s.push_str(&tail);
        }
    }
    s
}

const VERSION: &str = "who (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by Joseph Arceneaux, David MacKenzie, and Michael Stone.\n";

fn opt_error(msg: &str) -> ! {
    eprintln!("{}: {msg}", prog());
    usage(1);
}

/// getopt_long with permutation (glibc default): options are collected in
/// encounter order, non-options accumulate as operands.
fn parse_args(args: &[OsString], o: &mut Opts) -> Vec<OsString> {
    let mut operands: Vec<OsString> = Vec::new();
    let mut i = 0;
    let mut end_opts = false;
    while i < args.len() {
        let arg = args[i].to_string_lossy().into_owned();
        if end_opts || !arg.starts_with('-') || arg == "-" {
            operands.push(args[i].clone());
            i += 1;
            continue;
        }
        if arg == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, has_eq) = match long.split_once('=') {
                Some((n, _)) => (n, true),
                None => (long, false),
            };
            let matches: Vec<&LongOpt> = LONGOPTS
                .iter()
                .filter(|lo| lo.name.starts_with(name))
                .collect();
            let lo = if matches.len() == 1 {
                matches[0]
            } else if matches.is_empty() {
                opt_error(&format!("unrecognized option '--{long}'"));
            } else if let Some(exact) = matches.iter().find(|lo| lo.name == name) {
                exact
            } else if matches.iter().all(|m| m.val == matches[0].val) {
                // glibc: equivalent candidates (same val/has_arg) are
                // not ambiguous — first in longopts[] wins.
                matches[0]
            } else {
                let list = matches
                    .iter()
                    .map(|lo| format!("'--{}'", lo.name))
                    .collect::<Vec<_>>()
                    .join(" ");
                opt_error(&format!(
                    "option '--{long}' is ambiguous; possibilities: {list}"
                ));
            };
            if has_eq {
                opt_error(&format!("option '--{}' doesn't allow an argument", lo.name));
            }
            match lo.val {
                HELP_OPT => {
                    print!("{}", help_text());
                    std::process::exit(0);
                }
                VERSION_OPT => {
                    print!("{VERSION}");
                    std::process::exit(0);
                }
                _ => apply_long(o, lo.val),
            }
            i += 1;
            continue;
        }
        // short option cluster (no option in OPTSTRING takes an argument)
        for c in arg[1..].chars() {
            if !OPTSTRING.contains(c) {
                opt_error(&format!("invalid option -- '{c}'"));
            }
            apply_short(o, c);
        }
        i += 1;
    }
    operands
}

fn apply_long(o: &mut Opts, val: i32) {
    if val == LOOKUP {
        o.do_lookup = true;
    } else {
        apply_short(o, char::from_u32(val as u32).unwrap_or('?'));
    }
}

fn apply_short(o: &mut Opts, c: char) {
    match c {
        'a' => {
            o.need_boottime = true;
            o.need_deadprocs = true;
            o.need_login = true;
            o.need_initspawn = true;
            o.need_runlevel = true;
            o.need_clockchange = true;
            o.need_users = true;
            o.include_mesg = true;
            o.include_idle = true;
            o.include_exit = true;
            o.assumptions = false;
        }
        'b' => {
            o.need_boottime = true;
            o.assumptions = false;
        }
        'd' => {
            o.need_deadprocs = true;
            o.include_idle = true;
            o.include_exit = true;
            o.assumptions = false;
        }
        'H' => o.include_heading = true,
        'l' => {
            o.need_login = true;
            o.include_idle = true;
            o.assumptions = false;
        }
        'm' => o.my_line_only = true,
        'p' => {
            o.need_initspawn = true;
            o.assumptions = false;
        }
        'q' => o.short_list = true,
        'r' => {
            o.need_runlevel = true;
            o.include_idle = true;
            o.assumptions = false;
        }
        's' => o.short_output = true,
        't' => {
            o.need_clockchange = true;
            o.assumptions = false;
        }
        'T' | 'w' => o.include_mesg = true,
        'u' => {
            o.need_users = true;
            o.include_idle = true;
            o.assumptions = false;
        }
        _ => unreachable!(),
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn print_user(e: &UtEntry, boottime: i64, o: &Opts, hard: bool, tw: usize) {
    let (mesg, atime) = tty_stat(&e.line);
    let idlestr = if atime != 0 {
        idle_string(atime, boottime, now())
    } else {
        "  ?".to_string()
    };
    print_line(
        &e.user,
        mesg,
        &e.line,
        &time_string(e.tv_sec, hard),
        &idlestr,
        &e.pid.to_string(),
        &host_string(&e.host, o.do_lookup),
        "",
        o.include_mesg,
        o.include_idle,
        o.short_output,
        tw,
        o.include_exit,
    );
}

#[allow(clippy::too_many_arguments)]
fn emit(
    user: &str,
    line_field: &str,
    time_str: &str,
    idle: &str,
    pid: &str,
    comment: &str,
    exitstr: &str,
    state: char,
    o: &Opts,
    tw: usize,
) {
    print_line(
        user,
        state,
        line_field,
        time_str,
        idle,
        pid,
        comment,
        exitstr,
        o.include_mesg,
        o.include_idle,
        o.short_output,
        tw,
        o.include_exit,
    );
}

fn print_boottime(e: &UtEntry, o: &Opts, hard: bool, tw: usize) {
    emit(
        "",
        "system boot",
        &time_string(e.tv_sec, hard),
        "",
        "",
        "",
        "",
        ' ',
        o,
        tw,
    );
}

fn print_deadprocs(e: &UtEntry, o: &Opts, hard: bool, tw: usize) {
    emit(
        "",
        &e.line,
        &time_string(e.tv_sec, hard),
        "",
        &e.pid.to_string(),
        &format!("id={}", e.id),
        &format!("term={} exit={}", e.e_term, e.e_exit),
        ' ',
        o,
        tw,
    );
}

fn print_login(e: &UtEntry, o: &Opts, hard: bool, tw: usize) {
    emit(
        "LOGIN",
        &e.line,
        &time_string(e.tv_sec, hard),
        "",
        &e.pid.to_string(),
        &format!("id={}", e.id),
        "",
        ' ',
        o,
        tw,
    );
}

fn print_initspawn(e: &UtEntry, o: &Opts, hard: bool, tw: usize) {
    emit(
        "",
        &e.line,
        &time_string(e.tv_sec, hard),
        "",
        &e.pid.to_string(),
        &format!("id={}", e.id),
        "",
        ' ',
        o,
        tw,
    );
}

fn print_clockchange(e: &UtEntry, o: &Opts, hard: bool, tw: usize) {
    emit(
        "",
        "clock change",
        &time_string(e.tv_sec, hard),
        "",
        "",
        "",
        "",
        ' ',
        o,
        tw,
    );
}

fn print_runlevel(e: &UtEntry, o: &Opts, hard: bool, tw: usize) {
    let last = ((e.pid / 256) as u8) as char;
    let curr = ((e.pid % 256) as u8) as char;
    // C sprintf("%s %c", "run-level", runlevel): a NUL runlevel byte
    // truncates the string, leaving the trailing space.
    let runlevline = if curr == '\0' {
        "run-level ".to_string()
    } else {
        format!("run-level {curr}")
    };
    let comment = if (last as u32) >= 0x20 && (last as u32) <= 0x7e {
        format!("last={}", if last == 'N' { 'S' } else { last })
    } else {
        String::new()
    };
    emit(
        "",
        &runlevline,
        &time_string(e.tv_sec, hard),
        "",
        "",
        &comment,
        "",
        ' ',
        o,
        tw,
    );
}

fn print_heading(o: &Opts, tw: usize) {
    emit(
        "NAME", "LINE", "TIME", "IDLE", "PID", "COMMENT", "EXIT", ' ', o, tw,
    );
}

fn list_entries_who(entries: &[UtEntry]) {
    let names: Vec<String> = entries
        .iter()
        .filter(|e| !e.user.is_empty() && e.ut_type == USER_PROCESS)
        .map(extract_trimmed_name)
        .collect();
    print!("{}", names.join(" "));
    println!("\n# users={}", names.len());
}

fn scan_entries(entries: &[UtEntry], o: &Opts, hard: bool, tw: usize) {
    if o.include_heading {
        print_heading(o, tw);
    }
    let tty_line = if o.my_line_only {
        match stdin_tty_line() {
            Some(t) => Some(t),
            None => return,
        }
    } else {
        None
    };
    let mut boottime: i64 = i64::MIN;
    for e in entries {
        let matches_line = !o.my_line_only || tty_line.as_deref() == Some(e.line.as_str());
        if matches_line {
            let user_proc = !e.user.is_empty() && e.ut_type == USER_PROCESS;
            if o.need_users && user_proc {
                print_user(e, boottime, o, hard, tw);
            } else if o.need_runlevel && e.ut_type == RUN_LVL {
                print_runlevel(e, o, hard, tw);
            } else if o.need_boottime && e.ut_type == BOOT_TIME {
                print_boottime(e, o, hard, tw);
            } else if o.need_clockchange && e.ut_type == NEW_TIME {
                print_clockchange(e, o, hard, tw);
            } else if o.need_initspawn && e.ut_type == INIT_PROCESS {
                print_initspawn(e, o, hard, tw);
            } else if o.need_login && e.ut_type == LOGIN_PROCESS {
                print_login(e, o, hard, tw);
            } else if o.need_deadprocs && e.ut_type == DEAD_PROCESS {
                print_deadprocs(e, o, hard, tw);
            }
        }
        if e.ut_type == BOOT_TIME {
            boottime = e.tv_sec;
        }
    }
}

fn who_file(filename: &str, check_pids: bool, o: &Opts, hard: bool, tw: usize) {
    let entries = read_utmp(filename, check_pids, o.short_list);
    if o.short_list {
        list_entries_who(&entries);
    } else {
        scan_entries(&entries, o, hard, tw);
    }
}

fn main() -> ExitCode {
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut o = Opts {
        assumptions: true,
        ..Opts::default()
    };
    let operands = parse_args(&args, &mut o);

    if o.assumptions {
        o.need_users = true;
        o.short_output = true;
    }
    if o.include_exit {
        o.short_output = false;
    }
    let hard = hard_time_locale();
    let tw = time_format_width(hard);

    match operands.len() {
        0 => who_file(UTMP_FILE, true, &o, hard, tw),
        1 => {
            let f = operands[0].to_string_lossy().into_owned();
            who_file(&f, false, &o, hard, tw);
        }
        2 => {
            o.my_line_only = true;
            who_file(UTMP_FILE, true, &o, hard, tw);
        }
        _ => {
            let extra = operands[2].to_string_lossy();
            eprintln!("{}: extra operand {}", prog(), quote_locale(&extra));
            usage(1);
        }
    }
    ExitCode::SUCCESS
}

/// quote() = locale_quoting_style: ‘x’ under UTF-8 locales, 'x' otherwise.
fn locale_is_utf8() -> bool {
    unsafe {
        let p = libc::nl_langinfo(libc::CODESET);
        if p.is_null() {
            return false;
        }
        std::ffi::CStr::from_ptr(p)
            .to_string_lossy()
            .to_uppercase()
            .contains("UTF")
    }
}

/// quote() = locale_quoting_style: ‘x’ under UTF-8 locales, 'x' otherwise.
fn quote_locale(s: &str) -> String {
    if locale_is_utf8() {
        format!("‘{s}’")
    } else {
        format!("'{s}'")
    }
}
