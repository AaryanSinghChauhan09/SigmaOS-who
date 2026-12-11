//! who — show who is logged in (reads utmp).
#![forbid(unsafe_code)]

use std::fs;

/// One utmp entry.
#[derive(Debug, Clone)]
pub struct UtmpEntry {
    pub user: String,
    pub tty: String,
    pub host: String,
    pub time: i64,
}

/// Parse /var/run/utmp (glibc utmp binary format, 384 bytes/entry on x86_64).
pub fn read_utmp() -> Vec<UtmpEntry> {
    let data = match fs::read("/var/run/utmp") {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };
    const REC: usize = 384;
    let mut out = Vec::new();
    for chunk in data.chunks(REC) {
        if chunk.len() < REC {
            break;
        }
        // struct utmp layout (x86_64):
        // short ut_type(2) pad(2) int ut_pid(4) char ut_line[32] char ut_id[4]
        // char ut_user[32] char ut_host[256] struct exit_status(4)
        // int32 ut_session int32 tv_sec int32 tv_usec int32 ut_addr_v6[4] reserved
        let ut_type = i16::from_le_bytes([chunk[0], chunk[1]]);
        if ut_type != 7 {
            // USER_PROCESS only
            continue;
        }
        let line = cstr(&chunk[8..40]);
        let user = cstr(&chunk[44..76]);
        let host = cstr(&chunk[80..336]);
        let tv_sec = i32::from_le_bytes([chunk[340], chunk[341], chunk[342], chunk[343]]) as i64;
        out.push(UtmpEntry {
            user,
            tty: line,
            host,
            time: tv_sec,
        });
    }
    out
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// Format "Mon DD HH:MM" from unix time.
pub fn fmt_time(t: i64) -> String {
    // simple civil-from-days (Howard Hinnant algorithm)
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{} {:02} {:02}:{:02}",
        months[(m - 1) as usize],
        d,
        secs / 3600,
        (secs % 3600) / 60
    )
    .replace(
        &format!("{} {}", months[(m - 1) as usize], d),
        &format!("{} {}", months[(m - 1) as usize], d),
    );
    // pad day to width 2? GNU who pads day to 2 chars: "Jan  5" — handle:
    let _ = (y,);
    let mon = months[(m - 1) as usize];
    if d < 10 {
        format!("{mon} {d:2} {:02}:{:02}", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{mon} {d} {:02}:{:02}", secs / 3600, (secs % 3600) / 60)
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
