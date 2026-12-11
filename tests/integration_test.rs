use pretty_assertions::assert_eq;
use sigmaos_who::{fmt_time, read_utmp, UtmpEntry};

#[test]
fn fmt_time_known() {
    // 2024-01-01 00:00 UTC = 1704067200
    let s = fmt_time(1704067200);
    assert!(s.contains("Jan"));
    assert!(s.contains("01"));
    assert!(s.contains("00:00"));
}

#[test]
fn utmp_parse_does_not_panic() {
    let _ = read_utmp();
}
