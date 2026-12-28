use core::fmt::{self, Write};

fn is_leap_year(year: i16) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i16, month: u8) -> u8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct DateTime {
    date: Date,
    time: Time,
    time_zone: TimeZone,
}

/// Days since 1970-01-01 for a proleptic Gregorian date.
fn days_from_civil(year: i16, month: u8, day: u8) -> i64 {
    let y = year as i64 - (month <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl PartialOrd for DateTime {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DateTime {
    /// Orders chronologically by the instant in time (i.e. with the time zone
    /// offset applied). Values that denote the same instant but differ in
    /// representation are tie-broken by their fields, so that the ordering stays
    /// consistent with `Eq`.
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.instant()
            .cmp(&other.instant())
            .then_with(|| self.date.cmp(&other.date))
            .then_with(|| self.time.cmp(&other.time))
            .then_with(|| self.time_zone.cmp(&other.time_zone))
    }
}

impl DateTime {
    pub fn new(date: Date, time: Time, time_zone: TimeZone) -> DateTime {
        DateTime {
            date,
            time,
            time_zone,
        }
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn time(&self) -> Time {
        self.time
    }

    pub fn time_zone(&self) -> TimeZone {
        self.time_zone
    }

    /// (seconds since the Unix epoch, nanoseconds) in UTC.
    fn instant(&self) -> (i64, u32) {
        let days = days_from_civil(self.date.year(), self.date.month(), self.date.day());
        // `frac` may be >= 1e9 to represent a leap second.
        let secs = days * 86_400 + self.time.secs as i64 - self.time_zone.offset as i64
            + (self.time.frac / 1_000_000_000) as i64;
        (secs, self.time.frac % 1_000_000_000)
    }
}

impl fmt::Debug for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.date.fmt(f)?;
        f.write_char('T')?;
        self.time.fmt(f)?;
        self.time_zone.fmt(f)?;
        Ok(())
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.date.fmt(f)?;
        f.write_char(' ')?;
        self.time.fmt(f)?;
        self.time_zone.fmt(f)?;
        Ok(())
    }
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(C)]
pub struct Date {
    repr: u32,
}

impl Date {
    /// Creates a date.
    ///
    /// # Panics
    ///
    /// Panics if the date doesn't exist. See [`Date::new_opt`] for a fallible version.
    pub fn new(year: i16, month: u8, day: u8) -> Date {
        match Self::new_opt(year, month, day) {
            Some(date) => date,
            None => panic!("invalid date: year {year}, month {month}, day {day}"),
        }
    }

    /// Creates a date, or returns `None` if it doesn't exist in the (proleptic
    /// Gregorian) calendar.
    pub fn new_opt(year: i16, month: u8, day: u8) -> Option<Date> {
        if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
            return None;
        }

        // Most significant part first (with the year's sign bit flipped so negative
        // years sort first), so the derived ordering is chronological.
        let repr = (((year as u16 ^ 0x8000) as u32) << 16) | ((month as u32) << 8) | (day as u32);
        Some(Date { repr })
    }

    pub fn year(&self) -> i16 {
        ((self.repr >> 16) as u16 ^ 0x8000) as i16
    }

    pub fn day(&self) -> u8 {
        (self.repr & 0xFF) as u8
    }

    pub fn month(&self) -> u8 {
        ((self.repr >> 8) & 0xFF) as u8
    }
}

impl fmt::Debug for Date {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use core::fmt::Write;

        let year = self.year();

        if (0..=9999).contains(&year) {
            write_hundreds(f, (year / 100) as u8)?;
            write_hundreds(f, (year % 100) as u8)?;
        } else {
            // ISO 8601 requires the explicit sign for out-of-range years
            write!(f, "{year:+05}")?;
        }

        f.write_char('-')?;
        write_hundreds(f, self.month() as u8)?;
        f.write_char('-')?;
        write_hundreds(f, self.day() as u8)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        <Self as fmt::Debug>::fmt(&self, f)
    }
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(C)]
pub struct Time {
    pub secs: u32,
    pub frac: u32,
}

impl Time {
    pub fn from_hm(hour: u32, mins: u32) -> Time {
        Self::from_hms(hour, mins, 0)
    }

    pub fn from_hms(hour: u32, mins: u32, secs: u32) -> Time {
        Self::from_hmsn(hour, mins, secs, 0)
    }

    /// Creates a time without checking its parts. See [`Time::from_hmsn_opt`] for a
    /// checked version.
    pub fn from_hmsn(hour: u32, mins: u32, secs: u32, nano: u32) -> Time {
        let secs = hour * 3600 + mins * 60 + secs;
        Time { secs, frac: nano }
    }

    /// Creates a time, or returns `None` if any part is out of range.
    ///
    /// A leap second is represented as second 59 with `nano` from 1_000_000_000 up
    /// to 1_999_999_999.
    pub fn from_hmsn_opt(hour: u32, mins: u32, secs: u32, nano: u32) -> Option<Time> {
        let max_nano = if secs == 59 {
            1_999_999_999
        } else {
            999_999_999
        };
        if hour > 23 || mins > 59 || secs > 59 || nano > max_nano {
            return None;
        }
        Some(Self::from_hmsn(hour, mins, secs, nano))
    }

    pub fn hour(&self) -> u32 {
        self.hms().0
    }

    pub fn minute(&self) -> u32 {
        self.hms().1
    }

    pub fn second(&self) -> u32 {
        self.hms().2
    }

    pub fn nanosecond(&self) -> u32 {
        self.frac
    }

    pub(crate) fn hms(&self) -> (u32, u32, u32) {
        let sec = self.secs % 60;
        let mins = self.secs / 60;
        let min = mins % 60;
        let hour = mins / 60;
        (hour, min, sec)
    }
}

impl fmt::Debug for Time {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (hour, min, sec) = self.hms();
        let (sec, nano) = if self.frac >= 1_000_000_000 {
            (sec + 1, self.frac - 1_000_000_000)
        } else {
            (sec, self.frac)
        };

        use core::fmt::Write;
        write_hundreds(f, hour as u8)?;
        f.write_char(':')?;
        write_hundreds(f, min as u8)?;
        f.write_char(':')?;
        write_hundreds(f, sec as u8)?;

        if nano == 0 {
            Ok(())
        } else if nano % 1_000_000 == 0 {
            write!(f, ".{:03}", nano / 1_000_000)
        } else if nano % 1_000 == 0 {
            write!(f, ".{:06}", nano / 1_000)
        } else {
            write!(f, ".{nano:09}")
        }
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        <Self as fmt::Debug>::fmt(&self, f)
    }
}

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(C)]
pub struct TimeZone {
    offset: i32,
}

impl TimeZone {
    pub(crate) const fn hms(&self) -> (i32, i32, char) {
        let mins = self.offset.abs() / 60;
        let min = mins % 60;
        let hour = mins / 60;

        let sign = if self.offset < 0 { '-' } else { '+' };

        (hour, min, sign)
    }
}

impl TimeZone {
    pub const UTC: TimeZone = TimeZone { offset: 0 };

    pub const fn from_secs(offset: i32) -> TimeZone {
        TimeZone { offset }
    }

    pub const fn offset(&self) -> i32 {
        self.offset
    }
}

impl fmt::Debug for TimeZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.offset == 0 {
            f.write_char('Z')?;
        } else {
            let (hour, min, sign) = self.hms();

            use core::fmt::Write;
            f.write_char(sign)?;
            write_hundreds(f, hour as u8)?;
            f.write_char(':')?;
            write_hundreds(f, min as u8)?;
        }

        Ok(())
    }
}

impl fmt::Display for TimeZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        <Self as fmt::Debug>::fmt(&self, f)
    }
}

pub(crate) fn write_hundreds(w: &mut (impl Write + ?Sized), n: u8) -> fmt::Result {
    if n >= 100 {
        return Err(fmt::Error);
    }

    let tens = b'0' + n / 10;
    let ones = b'0' + n % 10;
    w.write_char(tens as char)?;
    w.write_char(ones as char)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cmp::Ordering;

    #[test]
    fn date_roundtrip() {
        for (y, m, d) in [(2024, 2, 29), (0, 1, 1), (-1, 12, 31), (-32768, 1, 1), (32767, 12, 31)] {
            let date = Date::new(y, m, d);
            assert_eq!((date.year(), date.month(), date.day()), (y, m, d));
        }
    }

    #[test]
    fn date_new_opt_checks_the_calendar() {
        for (y, m, d) in [(2024, 2, 29), (2000, 2, 29), (2026, 4, 30), (2026, 12, 31)] {
            assert!(Date::new_opt(y, m, d).is_some(), "{y}-{m}-{d}");
        }
        for (y, m, d) in [
            (2026, 0, 1),
            (2026, 13, 1),
            (2026, 1, 0),
            (2026, 1, 32),
            (2026, 2, 29),
            (1900, 2, 29),
            (2026, 4, 31),
        ] {
            assert!(Date::new_opt(y, m, d).is_none(), "{y}-{m}-{d}");
        }
    }

    #[test]
    fn time_from_hmsn_opt_checks_the_parts() {
        assert!(Time::from_hmsn_opt(23, 59, 59, 1_999_999_999).is_some());
        assert!(Time::from_hmsn_opt(24, 0, 0, 0).is_none());
        assert!(Time::from_hmsn_opt(0, 60, 0, 0).is_none());
        assert!(Time::from_hmsn_opt(0, 0, 60, 0).is_none());
        assert!(Time::from_hmsn_opt(0, 0, 58, 1_000_000_000).is_none());
        assert!(Time::from_hmsn_opt(0, 0, 59, 2_000_000_000).is_none());
    }

    #[test]
    fn date_ordering_is_chronological() {
        let dates = [
            Date::new(-5, 6, 1),
            Date::new(-1, 12, 31),
            Date::new(1999, 12, 31),
            Date::new(2000, 1, 1),
            Date::new(2000, 1, 2),
            Date::new(2000, 2, 1),
            Date::new(2001, 1, 1),
        ];
        for w in dates.windows(2) {
            assert!(w[0] < w[1], "{:?} < {:?}", w[0], w[1]);
        }
    }

    #[test]
    fn datetime_ordering_uses_instant() {
        let utc = |h| DateTime::new(Date::new(2020, 1, 1), Time::from_hm(h, 0), TimeZone::UTC);
        let plus1 = DateTime::new(
            Date::new(2020, 1, 1),
            Time::from_hm(2, 0),
            TimeZone::from_secs(3600),
        ); // 01:00Z
        assert!(plus1 > utc(0));
        assert!(plus1 < utc(2));
        assert_eq!(plus1.cmp(&utc(1)) == Ordering::Equal, false);
        assert_ne!(plus1, utc(1));

        // crosses a date boundary
        let late = DateTime::new(
            Date::new(2020, 1, 1),
            Time::from_hm(23, 0),
            TimeZone::from_secs(-3600 * 5),
        ); // 2020-01-02T04:00Z
        let next = DateTime::new(Date::new(2020, 1, 2), Time::from_hm(3, 0), TimeZone::UTC);
        assert!(late > next);

        let a = DateTime::new(Date::new(2020, 1, 1), Time::from_hmsn(0, 0, 0, 5), TimeZone::UTC);
        assert!(a > utc(0));
    }

    #[test]
    fn days_from_civil_known() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
    }
}
