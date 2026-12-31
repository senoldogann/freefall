//! Days and times as somebody writes them and as a page shows them, and the calendar of iOS, as far as it can be known by its shape: its words are those of the language of the phone.

use jiff::civil::{Date, Time};

use crate::ax::Rect;

use super::schedule::MONTHS;
use super::screen::{Item, Role};
use super::words::fold;

/// Whether this is a day or a time and nothing else.
pub fn is_moment(text: &str) -> bool {
    day(text).is_some() || time(text).is_some()
}

/// "9.3.2027", "2027-03-09", "9 Mart 2027", "Mar 9, 2027". Not "3/4/2027", which is one day here and another one elsewhere.
pub fn day(text: &str) -> Option<Date> {
    let folded = fold(text);
    let words: Vec<&str> = folded.split_whitespace().collect();
    let [first, second, third] = words[..] else { return None };
    let is_after = |sign: char| text.matches(sign).count() == 2;
    let (year, month, day) = match (named(first), named(second)) {
        (Some(month), _) => (third, month, second),
        (None, Some(month)) => (third, month, first),
        _ if is_after('-') => (first, second.parse().ok()?, third),
        _ if is_after('.') => (third, second.parse().ok()?, first),
        _ => return None,
    };
    if year.len() == 4 { Date::new(year.parse().ok()?, month, day.parse().ok()?).ok() } else { None }
}

/// "08:30", "8.30" or "8:30 PM".
pub fn time(text: &str) -> Option<Time> {
    let folded = fold(text);
    let words: Vec<&str> = folded.split_whitespace().collect();
    let (hour, minute, half) = match words[..] {
        [hour, minute] => (hour, minute, None),
        [hour, minute, half @ ("am" | "pm")] => (hour, minute, Some(half)),
        _ => return None,
    };
    let hour: i8 = hour.parse().ok()?;
    let hour = match half {
        None => hour,
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some(half) => hour % 12 + if half == "pm" { 12 } else { 0 },
    };
    if minute.len() == 2 && text.contains([':', '.']) { Time::new(hour, minute.parse().ok()?, 0, 0).ok() } else { None }
}

/// The number of a month by its name or the beginning of it, in either language.
pub fn month(name: &str) -> Option<i8> {
    named(fold(name).trim())
}

fn named(word: &str) -> Option<i8> {
    let is_it = |name: &str| word.len() >= 3 && fold(name).trim().starts_with(word);
    MONTHS.iter().zip(1..).find(|(name, _)| is_it(name.turkish) || is_it(name.english)).map(|(_, number)| number)
}

/// What a wheel stands at: 8 of "Saat 08" and of "8 o’clock", and of a month its number.
pub fn number(text: &str) -> Option<i32> {
    month(text).map(i32::from).or_else(|| fold(text).split_whitespace().find_map(|word| word.parse().ok()))
}

/// "Mart 2027", the first day of it.
fn first_day(text: &str) -> Option<Date> {
    let folded = fold(text);
    let (name, year) = folded.trim().split_once(' ')?;
    if year.len() == 4 { Date::new(year.parse().ok()?, named(name)?, 1).ok() } else { None }
}

/// What a control shows, whether iOS calls that its value or its name.
pub fn shown(item: &Item) -> &str {
    if item.value.is_empty() { &item.label } else { &item.value }
}

/// The calendar that iOS opens for a day.
pub struct Calendar<'a> {
    /// The first day of the month that it shows.
    pub month: Date,
    /// Says so, and goes on by a month or back if it is asked to. A press on it brings the wheels for month and year, and another one the days again.
    pub head: &'a Item,
    /// All days of the month, or none while the wheels are there.
    pub days: Vec<&'a Item>,
}

impl<'a> Calendar<'a> {
    /// `opened`: what can be pressed on what has opened.
    pub fn read(opened: &'a [Item]) -> Option<Self> {
        // nothing of a page looks like it: pages have calendars, too, each in its own way
        let buttons = || opened.iter().filter(|item| item.role == Role::Button && !item.is_web);
        let (head, month) = buttons().find_map(|item| Some((item, first_day(shown(item))?)))?;
        let length = usize::from(month.days_in_month().unsigned_abs());
        // "Cuma 19.3.", "Friday, March 19", and of today "Bugün, Perşembe 31.12."
        let says = |item: &Item, number: usize| fold(&item.label).split_whitespace().any(|word| word.parse() == Ok(number));
        let below = buttons().filter(|item| item.frame.y >= head.frame.y + head.frame.height);
        let days: Vec<&Item> = below.zip(1..=length).filter(|(item, number)| says(item, *number)).map(|(item, _)| item).collect();
        Some(Self { month, head, days: if days.len() == length { days } else { Vec::new() } })
    }
}

/// The wheels that iOS opens for a time, or for a month and a year, from left to right.
pub fn wheels(opened: &[Item]) -> Vec<&Item> {
    let mut wheels: Vec<&Item> = opened.iter().filter(|item| item.role == Role::Wheel && !item.is_web).collect();
    wheels.sort_by(|one, other| one.frame.x.total_cmp(&other.frame.x));
    wheels
}

/// What closes either of them and keeps what was chosen, if one is open. An iPhone tells the two buttons below, the last of which does it. In a simulator they are one bar without a name for each,
/// and there is something around, over all of the screen, that closes it (iOS 27.2, 2026-12-31).
pub fn way_out(opened: &[Item], screen: Rect) -> Option<&Item> {
    let is_around = |item: &&Item| item.frame.width >= screen.width && item.frame.height >= screen.height;
    let calendar = Calendar::read(opened);
    let is_open = calendar.is_some() || !wheels(opened).is_empty();
    let is_of_it = |item: &Item| calendar.as_ref().is_some_and(|calendar| calendar.head.object == item.object || calendar.days.iter().any(|day| day.object == item.object));
    let buttons = || opened.iter().filter(|item| item.role == Role::Button && !item.is_web);
    let place = |item: &Item| (item.frame.y, item.frame.x);
    let last = || buttons().filter(|item| is_open && !is_of_it(item)).max_by(|one, other| place(one).partial_cmp(&place(other)).unwrap_or(std::cmp::Ordering::Equal));
    buttons().find(is_around).or_else(last)
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time as at};

    use super::*;

    #[test]
    fn a_day_is_read_as_people_and_pages_write_it() {
        for text in ["9.3.2027", "09.03.2027", "2027-03-09", "9 Mart 2027", "9 Mar 2027", "Mar 9, 2027", "March 9, 2027", "9. mart 2027"] {
            assert_eq!(day(text), Some(date(2027, 3, 9)), "{text}");
        }
        for text in ["3/9/2027", "31.2.2027", "9.3.27", "9 Mart", "2027", "1.2.3.2027", "Economy", "Vagon 5, sessiz", "", "2-3-4567"] {
            assert_eq!(day(text), None, "{text}");
        }
        assert_eq!(["7 Nisan 1985", "Ağu 1, 2027", "1 Aralık 2027", "12 May 2027"].map(day), [date(1985, 4, 7), date(2027, 8, 1), date(2027, 12, 1), date(2027, 5, 12)].map(Some));
    }

    #[test]
    fn a_wheel_says_where_it_stands() {
        assert_eq!(["Saat 08", "00 dakika", "8 o’clock", "2027", "Mart", "March", "AM"].map(number), [Some(8), Some(0), Some(8), Some(2027), Some(3), Some(3), None]);
    }

    #[test]
    fn a_time_is_read_as_people_and_pages_write_it() {
        assert_eq!(["08:30", "8.30", "8:30 AM", "8:30\u{202f}PM", "12:05 AM", "12:05 PM", "23:59"].map(time), [at(8, 30, 0, 0), at(8, 30, 0, 0), at(8, 30, 0, 0), at(20, 30, 0, 0), at(0, 5, 0, 0), at(12, 5, 0, 0), at(23, 59, 0, 0)].map(Some));
        for text in ["8", "24:00", "13:00 PM", "8:3", "8 30", "Direct only", "12,50", "9.3.2027", ""] {
            assert_eq!(time(text), None, "{text}");
        }
    }
}
