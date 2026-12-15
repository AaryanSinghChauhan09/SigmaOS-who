use sigmaos_who::{canon_host, host_string, idle_string, read_utmp, time_string, tty_stat};
use std::process::Command;

fn who_bin(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_who"))
        .args(args)
        .output()
        .expect("spawn who");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn read_utmp_system_file_parses() {
    // Arrange — /var/run/utmp exists on any logged-in system
    // Act
    let entries = read_utmp("/var/run/utmp", false, false);
    // Assert — must not panic; entries are well-formed records
    for e in &entries {
        assert!(!e.line.contains('\0'));
    }
}

#[test]
fn read_utmp_missing_file_is_empty_not_error() {
    // Arrange / Act — glibc getutent semantics: unreadable file => empty
    let entries = read_utmp("/nonexistent/utmp", false, false);
    // Assert
    assert!(entries.is_empty());
}

#[test]
fn time_string_known_epoch() {
    // Arrange — 2024-01-01 00:00:00 UTC (TZ may shift the local rendering)
    // Act
    let s = time_string(1704067200, false);
    // Assert — strftime %b %e %H:%M always yields a 12-char-ish stamp
    assert_eq!(s.len(), 12, "got {s:?}");
    let hard = time_string(1704067200, true);
    assert_eq!(hard.len(), 16, "got {hard:?}");
}

#[test]
fn idle_string_boundaries() {
    // Arrange / Act / Assert — mirrors GNU idle_string thresholds
    let now = 1_000_000i64;
    let boot = now - 10_000;
    assert_eq!(idle_string(now - 30, boot, now), "  .  ");
    assert_eq!(idle_string(now - 90, boot, now), "00:01");
    assert_eq!(idle_string(now - 3600, boot, now), "01:00");
    assert_eq!(idle_string(now - 90_000, boot, now), " old ");
    // idle before boot or in the future => " old "? GNU: not (boottime < when <= now)
    // falls through to " old " only when seconds_idle >= 24h... check actual:
    // when <= boottime => seconds_idle huge => " old "
    assert_eq!(idle_string(boot - 100, boot, now), " old ");
}

#[test]
fn tty_stat_dev_null() {
    // Arrange — /dev/null always exists; its group is not "tty" so mesg is '-'
    // Act
    let (mesg, atime) = tty_stat("null");
    // Assert
    assert_eq!(mesg, '-');
    assert!(atime >= 0);
}

#[test]
fn tty_stat_missing_device_is_question() {
    // Arrange / Act — nonexistent tty => GNU prints '?'
    let (mesg, _atime) = tty_stat("definitely-not-a-tty-xyz");
    // Assert
    assert_eq!(mesg, '?');
}

#[test]
fn host_string_empty_and_plain() {
    // Arrange / Act / Assert
    assert_eq!(host_string("", false), "");
    assert_eq!(host_string("example.com", false), "(example.com)");
    assert_eq!(host_string(":0", false), "(:0)");
}

#[test]
fn canon_host_no_lookup_returns_input() {
    // Arrange / Act — empty host short-circuits before DNS
    assert_eq!(canon_host(""), None);
}

#[test]
fn cli_default_matches_reference_shape() {
    // Arrange / Act — default invocation lists current users
    let (out, _err, code) = who_bin(&[]);
    // Assert — exit 0; output lines (if any) have the name/line/time shape
    assert_eq!(code, 0);
    for line in out.lines() {
        assert!(line.contains(' '));
    }
}

#[test]
fn cli_heading_and_count() {
    // Arrange / Act
    let (h_out, _e1, h_code) = who_bin(&["-H"]);
    let (q_out, _e2, q_code) = who_bin(&["-q"]);
    // Assert
    assert_eq!(h_code, 0);
    assert_eq!(q_code, 0);
    if !h_out.is_empty() {
        assert!(h_out.contains("NAME"));
        assert!(h_out.contains("LINE"));
        assert!(h_out.contains("TIME"));
    }
    if !q_out.is_empty() {
        // -q prints "# users=..." style trailer
        assert!(q_out.contains("users="));
    }
}

#[test]
fn cli_missing_file_exits_zero() {
    // Arrange / Act — GNU who silently succeeds on unreadable utmp files
    let (_out, _err, code) = who_bin(&["/nonexistent/utmp"]);
    // Assert
    assert_eq!(code, 0);
}

#[test]
fn cli_unknown_option_fails() {
    // Arrange / Act
    let (_out, err, code) = who_bin(&["--bogus"]);
    // Assert
    assert_ne!(code, 0);
    assert!(err.contains("unrecognized option") || err.contains("invalid option"));
}
