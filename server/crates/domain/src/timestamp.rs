//! A timestamp as the outside services write it (ISO 8601, UTC), read as seconds since the Unix epoch and written from them:
//! Jellyfin's, Subsonic's, Lidarr's and Spotify's dates, and the listening files imported; and a day's civil date. Pure.

/// Seconds since the Unix epoch for `YYYY-MM-DDTHH:MM:SS[.fraction]Z`; `None` if it does not parse.
pub fn parse_iso_epoch(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    Some(days_of(y, m as u32, d as u32) * 86_400 + hh * 3_600 + mm * 60 + ss)
}

/// Seconds since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ`: how the Subsonic API writes dates and Jellyfin's queries take them.
pub fn iso(epoch: i64) -> String {
    let (y, m, d) = civil(epoch.div_euclid(86_400));
    let secs = epoch.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// The civil date (year, month 1–12, day) of a day since 1970-01-01 (Howard Hinnant's algorithm).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// The day since 1970-01-01 of a civil date (`civil`'s inverse).
pub fn days_of(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates_parse_to_epoch_seconds() {
        assert_eq!(parse_iso_epoch("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_epoch("2000-03-01T00:00:00.1234567Z"), Some(951_868_800));
        assert_eq!(parse_iso_epoch("2026-10-12T13:28:00.5Z"), Some(1_791_811_680));
        assert_eq!(parse_iso_epoch("2026-10-15T11:51:26Z"), Some(1_792_065_086));
        assert_eq!(parse_iso_epoch("not a date"), None);
        assert_eq!(parse_iso_epoch("2026-13-12T13:28:00Z"), None);
    }

    #[test]
    fn epoch_seconds_become_iso_dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso(1_791_811_680), "2026-10-12T13:28:00Z");
        assert_eq!(iso(1_792_065_086), "2026-10-15T11:51:26Z");
        assert_eq!(iso(-1), "1969-12-31T23:59:59Z");
        assert_eq!(parse_iso_epoch(&iso(951_868_800)), Some(951_868_800), "and back");
    }

    #[test]
    fn a_day_has_its_civil_date_and_back() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(-1), (1969, 12, 31));
        assert_eq!(civil(days_of(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(days_of(2026, 10, 23) - days_of(2026, 10, 1), 22);
        for day in (-200_000..200_000).step_by(37) {
            let (y, m, d) = civil(day);
            assert_eq!(days_of(y, m, d), day, "{y}-{m}-{d}");
        }
    }
}
