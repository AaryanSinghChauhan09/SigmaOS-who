# SigmaOS-who

`SigmaOS-who` is a byte-faithful Rust port of the `who(1)` command: it
reports which users are currently logged in by reading the utmp
accounting file.

## What it does

`who [OPTION]... [ FILE | ARG1 ARG2 ]` prints one line per login session
in the format `name line time [idle] [pid] [comment] [exit]`.

Supported surface:

- **utmp parsing** — glibc `struct utmp` 384-byte records (type, pid,
  line, id, user, host, exit status, session, timestamp), all entry
  types: `USER_PROCESS`, `BOOT_TIME`, `RUN_LVL`, `NEW_TIME`,
  `INIT_PROCESS`, `LOGIN_PROCESS`, `DEAD_PROCESS`.
- **read_utmp semantics** — `READ_UTMP_CHECK_PIDS` drops user entries
  whose pid no longer exists (ESRCH), `READ_UTMP_USER_PROCESS` for
  `-q`, plus the Linux boot-time fixups (Raspbian runlevel timestamp
  copy, Alpine `/proc/stat` btime fallback).
- **Options** — `-a/--all`, `-b/--boot`, `-d/--dead`, `-H/--heading`,
  `-l/--login`, `-m`, `-p/--process`, `-q/--count`, `-r/--runlevel`,
  `-s/--short`, `-t/--time`, `-T/-w/--mesg/--message/--writable`,
  `-u/--users`, `--lookup`, `--help`, `--version`; getopt_long with
  unique-prefix abbreviation and permutation.
- **Tty state** — `+`/`-`/`?` mesg status from `/dev/<line>` stat
  (group `tty` + `S_IWGRP`), idle time `.`/`HH:MM`/`old` from atime.
- **Time formats** — `%Y-%m-%d %H:%M` in hard locales, `%b %e %H:%M`
  otherwise, via libc `strftime`/`localtime`.
- **`who am i` / `-m`** — restricts output to the stdin tty's utmp line.
- **`--lookup`** — canonicalizes hostnames via `getaddrinfo`
  (`AI_CANONNAME`), X-display `:N` suffix preserved.

## Build & test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## See Also

- [SigmaOS-users](https://github.com/AaryanSinghChauhan09/SigmaOS-users) —
  sibling login-account reporter
- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet
  connector and registry
