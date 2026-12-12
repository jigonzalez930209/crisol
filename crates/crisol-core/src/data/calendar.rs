//! Dates and times as text.

/// `YYYY-MM-DD` for a day counted from 1970-01-01, in the proleptic Gregorian calendar.
pub(crate) fn date(days: i64) -> String {
    // Howard Hinnant's `civil_from_days`, in `i128` so no input can overflow.
    let shifted = i128::from(days) + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + i128::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// `YYYY-MM-DD HH:MM:SS` for nanoseconds counted from 1970-01-01 UTC, with the fraction
/// of a second when there is one.
pub(crate) fn time(nanoseconds: i64) -> String {
    const SECOND: i64 = 1_000_000_000;
    let seconds = nanoseconds.div_euclid(SECOND);
    let fraction = nanoseconds.rem_euclid(SECOND);
    let of_day = seconds.rem_euclid(86_400);
    let mut text = format!(
        "{} {:02}:{:02}:{:02}",
        date(seconds.div_euclid(86_400)),
        of_day / 3_600,
        of_day / 60 % 60,
        of_day % 60
    );
    if fraction != 0 {
        let digits = format!("{fraction:09}");
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::column::CellValue;
    use super::*;

    #[test]
    fn days_and_nanoseconds_read_as_calendar_dates() {
        assert_eq!(CellValue::Date(0).to_text(), "1970-01-01");
        assert_eq!(CellValue::Date(20_455).to_text(), "2026-01-02");
        assert_eq!(CellValue::Date(-1).to_text(), "1969-12-31");
        assert_eq!(CellValue::Date(11_016).to_text(), "2000-02-29");
        assert_eq!(CellValue::Time(0).to_text(), "1970-01-01 00:00:00");
        assert_eq!(CellValue::Time(-1).to_text(), "1969-12-31 23:59:59.999999999");
        assert_eq!(
            CellValue::Time(1_767_323_045_500_000_000).to_text(),
            "2026-01-02 03:04:05.5"
        );
        // Nothing a column can hold panics.
        assert!(!date(i64::MAX).is_empty() && !date(i64::MIN).is_empty());
        assert!(!time(i64::MAX).is_empty() && !time(i64::MIN).is_empty());
    }
}
