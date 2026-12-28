use core::str::FromStr;

use udled::{
    AsChar, Buffer, EOF, Input, Reader, Tokenizer, TokenizerExt,
    tokenizers::{Digit, Peek, or},
};

use crate::{Date, DateTime, Time, time::TimeZone};

const TWO_DIGITS: (Digit, Digit) = (Digit(10), Digit(10));
const FOUR_DIGITS: (Digit, Digit, Digit, Digit) = (Digit(10), Digit(10), Digit(10), Digit(10));

/// The digits after the decimal point of a second, as nanoseconds.
///
/// Digits beyond nanosecond precision are truncated.
struct FractionParser;

impl<'input, B> Tokenizer<'input, B> for FractionParser
where
    B: Buffer<'input>,
    B::Item: AsChar,
{
    type Token = u32;

    fn to_token(&self, reader: &mut Reader<'_, 'input, B>) -> Result<Self::Token, udled::Error> {
        let mut nano = 0;
        let mut scale = 100_000_000;

        loop {
            nano += reader.parse(Digit(10))?.value * scale;
            scale /= 10;

            if !reader.is(Digit(10)) {
                return Ok(nano);
            }
        }
    }

    fn peek(&self, reader: &mut Reader<'_, 'input, B>) -> bool {
        reader.is(Digit(10))
    }
}

pub struct DateParser;

impl<'input, B> Tokenizer<'input, B> for DateParser
where
    B: Buffer<'input>,
    B::Item: AsChar,
{
    type Token = Date;

    fn to_token(&self, reader: &mut Reader<'_, 'input, B>) -> Result<Self::Token, udled::Error> {
        let (year, _, month, _, day) = reader.parse((
            FOUR_DIGITS.into_integer(10),
            '-',
            TWO_DIGITS.into_integer(10),
            '-',
            TWO_DIGITS.into_integer(10),
        ))?;

        Date::new_opt(year.value as _, month.value as _, day.value as _)
            .ok_or_else(|| reader.error("invalid date"))
    }

    fn eat(&self, reader: &mut Reader<'_, 'input, B>) -> Result<(), udled::Error> {
        reader.eat((FOUR_DIGITS, '-', TWO_DIGITS, '-', TWO_DIGITS))
    }

    fn peek(&self, reader: &mut Reader<'_, 'input, B>) -> bool {
        reader.is(Peek((Digit(10), Digit(10), Digit(10)), Digit(10)))
    }
}

pub struct TimeParser;

impl<'input, B> Tokenizer<'input, B> for TimeParser
where
    B: Buffer<'input>,
    B::Item: AsChar,
{
    type Token = Time;

    fn to_token(&self, reader: &mut Reader<'_, 'input, B>) -> Result<Self::Token, udled::Error> {
        let parser = TWO_DIGITS.into_integer(10);

        let (hour, _, min, _, secs) = reader.parse((&parser, ':', &parser, ':', &parser))?;

        let nano = if reader.is('.') {
            reader.eat('.')?;
            reader.parse(FractionParser)?
        } else {
            0
        };

        // Second 60 is a leap second, which `Time` keeps as an overflowing fraction.
        let (secs, nano) = match secs.value as u32 {
            60 => (59, nano + 1_000_000_000),
            secs => (secs, nano),
        };

        Time::from_hmsn_opt(hour.value as _, min.value as _, secs, nano)
            .ok_or_else(|| reader.error("invalid time"))
    }

    fn eat(&self, reader: &mut Reader<'_, 'input, B>) -> Result<(), udled::Error> {
        reader.eat((TWO_DIGITS, ':', TWO_DIGITS, ':', TWO_DIGITS))?;

        if reader.is('.') {
            reader.eat('.')?;
            reader.eat(FractionParser)?;
        }

        Ok(())
    }

    fn peek(&self, reader: &mut Reader<'_, 'input, B>) -> bool {
        reader.is(Peek(TWO_DIGITS, ':'))
    }
}

pub struct TimeZoneParser;

impl<'input, B> Tokenizer<'input, B> for TimeZoneParser
where
    B: Buffer<'input>,
    B::Item: AsChar,
{
    type Token = TimeZone;

    fn to_token(&self, reader: &mut Reader<'_, 'input, B>) -> Result<Self::Token, udled::Error> {
        let (sign, h, m) = or(
            // Utc
            'z'.or('Z').map_ok(|_| (0i32, 0u32, 0u32)),
            // Offset
            (
                // Sign
                '-'.map_ok(|_| -1).or('+'.map_ok(|_| 1)),
                // Hour
                TWO_DIGITS.into_integer(10).map_ok(|m| m.value as u32),
                ':'.optional(),
                // Optional Minute
                TWO_DIGITS
                    .into_integer(10)
                    .optional()
                    .map_ok(|m| m.map(|m| m.value as u32).unwrap_or(0)),
            )
                .map_ok(|(sign, h, _, m)| (sign.unify(), h, m)),
        )
        .map_ok(|m| m.unify())
        .parse(reader)?;

        if h > 23 || m > 59 {
            return Err(reader.error("invalid time zone offset"));
        }

        let secs = h * 3600 + m * 60;

        Ok(TimeZone::from_secs(secs as i32 * sign))
    }

    fn eat(&self, reader: &mut Reader<'_, 'input, B>) -> Result<(), udled::Error> {
        reader.eat(or(
            // UTC
            'z'.or('Z'),
            // Offset
            (
                '-'.or('+'),
                TWO_DIGITS,
                ':'.optional(),
                TWO_DIGITS.optional(),
            ),
        ))
    }

    fn peek(&self, reader: &mut Reader<'_, 'input, B>) -> bool {
        reader.is(Peek(('+'.or('-'), Digit(10)), Digit(10)))
    }
}

pub struct DateTimeParser;

impl<'input, B> Tokenizer<'input, B> for DateTimeParser
where
    B: Buffer<'input>,
    B::Item: AsChar,
{
    type Token = DateTime;

    fn to_token(&self, reader: &mut Reader<'_, 'input, B>) -> Result<Self::Token, udled::Error> {
        let (date, _, time, time_zone) =
            reader.parse((DateParser, 'T'.or(' '), TimeParser, TimeZoneParser))?;

        Ok(DateTime::new(date, time, time_zone))
    }

    fn eat(&self, reader: &mut Reader<'_, 'input, B>) -> Result<(), udled::Error> {
        reader.eat((DateParser, 'T'.or(' '), TimeParser, TimeZoneParser))?;
        Ok(())
    }

    fn peek(&self, reader: &mut Reader<'_, 'input, B>) -> bool {
        reader.is(Peek(FOUR_DIGITS, '-'))
    }
}

impl FromStr for Time {
    type Err = udled::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Input::new(s.as_bytes()).parse((TimeParser, EOF).map_ok(|m| m.0))
    }
}

impl FromStr for Date {
    type Err = udled::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Input::new(s.as_bytes()).parse((DateParser, EOF).map_ok(|m| m.0))
    }
}

impl FromStr for DateTime {
    type Err = udled::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Input::new(s.as_bytes()).parse((DateTimeParser, EOF).map_ok(|m| m.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    #[test]
    fn fraction_is_scaled_by_its_digits() {
        for (text, nano) in [
            ("08:30:00", 0),
            ("08:30:00.2", 200_000_000),
            ("08:30:00.25", 250_000_000),
            ("08:30:00.250000", 250_000_000),
            ("08:30:00.000000025", 25),
            ("08:30:00.1234567899", 123_456_789),
        ] {
            assert_eq!(text.parse::<Time>().unwrap(), Time::from_hmsn(8, 30, 0, nano), "{text}");
        }
        for text in ["08:30:00.", "08:30:00.-5"] {
            assert!(text.parse::<Time>().is_err(), "{text}");
        }
    }

    #[test]
    fn display_parses_back() {
        for nano in [0, 5, 250_000_000, 250_000, 123_456_789, 1_000_000_000, 1_500_000_000] {
            let time = Time::from_hmsn(23, 59, 59, nano);
            assert_eq!(time.to_string().parse::<Time>().unwrap(), time);

            let datetime = DateTime::new(Date::new(2016, 12, 31), time, TimeZone::from_secs(-5400));
            assert_eq!(datetime.to_string().parse::<DateTime>().unwrap(), datetime);
        }
    }

    #[test]
    fn invalid_values_are_errors() {
        for text in ["2026-13-01", "2026-00-01", "2026-01-00", "2026-01-32", "2026-02-31"] {
            assert!(text.parse::<Date>().is_err(), "{text}");
        }
        for text in ["25:99:99", "24:00:00", "00:60:00", "00:00:61"] {
            assert!(text.parse::<Time>().is_err(), "{text}");
        }
        for text in [
            "2026-02-31T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:00:00+24:00",
            "2026-01-01T00:00:00+01:60",
        ] {
            assert!(text.parse::<DateTime>().is_err(), "{text}");
        }
    }

    #[test]
    fn peek_requires_the_whole_prefix() {
        fn is<T>(text: &str, parser: T) -> bool
        where
            T: for<'a> Tokenizer<'a, &'a [u8]>,
        {
            Input::new(text.as_bytes()).is(parser)
        }

        assert!(is("2026-01-01", DateParser));
        assert!(!is("202-01-01", DateParser));
        assert!(is("08:30:00", TimeParser));
        assert!(!is("08-30", TimeParser));
        assert!(is("+01:00", TimeZoneParser));
        assert!(!is("+1:00", TimeZoneParser));
        assert!(is("2026-01-01T00:00:00Z", DateTimeParser));
        assert!(!is("20260101", DateTimeParser));
    }
}
