const OCTETS: usize = 7;
const SECONDS_PER_DAY: i64 = 24 * 60 * 60;
const SECONDS_PER_QUARTER: i64 = 15 * 60;
const MOST_QUARTERS: u8 = 14 * 4;
const DAYS_BEFORE_2000: i64 = 10957;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment {
    pub unix_seconds: i64,
    pub quarters_from_utc: i8,
}

impl Moment {
    pub(crate) fn decode(octets: [u8; OCTETS]) -> Option<Self> {
        let [year, month, day, hour, minute, second, zone] = octets;
        let quarters = decimal(zone & !0x08)
            .filter(|quarters| *quarters <= MOST_QUARTERS)?
            .cast_signed();
        let quarters_from_utc = if zone & 0x08 == 0 {
            quarters
        } else {
            -quarters
        };
        let year = i64::from(decimal(year)?);
        let month = within(month, 1, 12)?;
        let day = within(day, 1, days_in(year, month))?;
        let of_day =
            (within(hour, 0, 23)? * 60 + within(minute, 0, 59)?) * 60 + within(second, 0, 59)?;
        let days = days_before(year, month) + day - 1;
        Some(Self {
            unix_seconds: days * SECONDS_PER_DAY + of_day
                - i64::from(quarters_from_utc) * SECONDS_PER_QUARTER,
            quarters_from_utc,
        })
    }

    pub(crate) fn encode(self) -> [u8; OCTETS] {
        let local = self.unix_seconds + i64::from(self.quarters_from_utc) * SECONDS_PER_QUARTER;
        let days = local.div_euclid(SECONDS_PER_DAY);
        let of_day = local.rem_euclid(SECONDS_PER_DAY);
        let year = (0..99)
            .find(|year| days < days_before(year + 1, 1))
            .unwrap_or(99);
        let month = (1..12)
            .find(|month| days < days_before(year, month + 1))
            .unwrap_or(12);
        let sign = if self.quarters_from_utc < 0 { 0x08 } else { 0 };
        let [year, month, day, hour, minute, second, zone] = [
            year,
            month,
            days - days_before(year, month) + 1,
            of_day / 3600,
            of_day / 60 % 60,
            of_day % 60,
            i64::from(self.quarters_from_utc.unsigned_abs()),
        ]
        .map(swapped);
        [year, month, day, hour, minute, second, zone | sign]
    }
}

fn decimal(octet: u8) -> Option<u8> {
    let (tens, ones) = (octet & 0xF, octet >> 4);
    (tens < 10 && ones < 10).then_some(tens * 10 + ones)
}

const fn swapped(value: i64) -> u8 {
    let value = value.rem_euclid(100).to_le_bytes()[0];
    ((value % 10) << 4) | (value / 10)
}

fn within(octet: u8, first: i64, last: i64) -> Option<i64> {
    decimal(octet)
        .map(i64::from)
        .filter(|value| (first..=last).contains(value))
}

const fn days_in(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_before(year: i64, month: i64) -> i64 {
    let months: i64 = (1..month).map(|month| days_in(year, month)).sum();
    DAYS_BEFORE_2000 + year * 365 + (year + 3) / 4 + months
}
