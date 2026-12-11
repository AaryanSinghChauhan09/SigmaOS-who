#![forbid(unsafe_code)]
use sigmaos_who::{fmt_time, read_utmp};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "--version") {
        println!("Usage: who [OPTION]... [ FILE | ARG1 ARG2 ]\n\nPrint information about users who are currently logged in.\n\n  -a, --all         same as -b -d --login -p -r -t -T -u\n  -b, --boot        time of last system boot\n  -d, --dead        print dead processes\n  -H, --heading     print line of column headings\n  -l, --login       print system login processes\n  -m                only hostname and user associated with stdin\n  -p, --process     print active processes spawned by init\n  -q, --count       all login names and number of users logged on\n  -r, --runlevel    print current runlevel\n  -s, --short       print only name, line, and time (default)\n  -t, --time        print last system clock change\n  -T, --mesg        add user's message status as +, - or ?\n  -u, --users       list users logged in\n  -w, --mesg        same as -T\n  --ips            print ips instead of hostnames\n  --lookup         attempt to canonicalize hostnames via DNS\n      --help        display this help and exit\n      --version     output version information and exit");
        return ExitCode::SUCCESS;
    }
    let entries = read_utmp();
    if args.iter().any(|a| a == "-q" || a == "--count") {
        let mut users: Vec<&str> = entries.iter().map(|e| e.user.as_str()).collect();
        users.sort();
        users.dedup();
        println!("{}", users.join(" "));
        println!("# users={}", users.len());
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-H" || a == "--heading") {
        println!("NAME     LINE         TIME             COMMENT");
    }
    for e in &entries {
        println!(
            "{:<8} {:<12} {} {}",
            e.user,
            e.tty,
            fmt_time(e.time),
            e.host
        );
    }
    ExitCode::SUCCESS
}
