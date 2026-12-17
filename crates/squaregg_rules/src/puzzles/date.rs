//! The days of the daily puzzles, counted from 1 January 1970.

/// Year, month and day.
pub fn date_of(day: u32) -> (u32, u32, u32) {
    let mut year = 1970;
    let mut left = day;
    while left >= days_in_year(year) {
        left -= days_in_year(year);
        year += 1;
    }
    let mut month = 1;
    while left >= days_in_month(year, month) {
        left -= days_in_month(year, month);
        month += 1;
    }
    (year, month, left + 1)
}

/// `None` if there is no such day.
pub fn day_of(year: u32, month: u32, day: u32) -> Option<u32> {
    let exists = (1970..10_000).contains(&year)
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day);
    let years = || (1970..year).map(days_in_year).sum::<u32>();
    let months = || {
        (1..month)
            .map(|month| days_in_month(year, month))
            .sum::<u32>()
    };
    exists.then(|| years() + months() + day - 1)
}

fn is_leap_year(year: u32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_year(year: u32) -> u32 {
    365 + is_leap_year(year) as u32
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 => 28 + is_leap_year(year) as u32,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_has_its_date() {
        assert_eq!(date_of(0), (1970, 1, 1));
        assert_eq!(date_of(19_782), (2024, 2, 29));
        assert_eq!(date_of(20_804), (2026, 12, 17));
        for day in 0..50_000 {
            let (year, month, date) = date_of(day);
            assert_eq!(day_of(year, month, date), Some(day));
        }
        for (year, month, day) in [(2026, 2, 29), (2026, 13, 1), (2026, 0, 1), (1969, 12, 31)] {
            assert_eq!(day_of(year, month, day), None);
        }
    }
}
