//! What iOS opens for a day or a time on a page: a calendar or wheels, as our reader is told of them on a Turkish iPhone with iOS 27.2 (2026-12-31). The month is one thing that goes on when it is
//! asked to. What is chosen stands in the field at once, and a field without a value gets today or now as soon as it is pressed. No calendar minds the first and the last day that a page allows
//! (WebKit, `WKDateTimeInputControl.mm`). In a simulator the buttons below it are one bar, and there is something around it (`tests/real_ios.rs`).

use freefall::ax::{Element, traits};
use jiff::civil::{Date, Time, date, time};
use jiff::{ToSpan, Zoned};
use tokio::time::Instant;

use super::{HEIGHT, WIDTH, element};

const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const WEEKDAYS: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];

/// What is of a calendar has the numbers from here to [`END`].
pub const START: u64 = 20;
pub const END: u64 = 90;
const HEAD: u64 = 20;
const MONTH: u64 = 21;
const YEAR: u64 = 22;
const HOUR: u64 = 23;
const MINUTE: u64 = 24;
const RESET: u64 = 25;
const DONE: u64 = 26;
const AROUND: u64 = 27;
const BAR: u64 = 28;
/// The first day of the month has the number after this one.
const DAYS: u64 = 50;

#[derive(Clone, Copy)]
enum Asks {
    /// The day that is chosen, the first day of the month that is shown, and whether the wheels for month and year are there instead of its days.
    Day { chosen: Date, shown: Date, is_on_wheels: bool },
    Time(Time),
}

#[derive(Clone)]
pub struct Calendar {
    /// The number of the field on the page.
    pub field: u64,
    asks: Asks,
    closes: Closes,
}

/// What closes it.
#[derive(Clone, Copy)]
pub enum Closes {
    ByButtons,
    /// As in a simulator: what lies around it, over all of the screen. That and the bar below are told before anything else of it is.
    Around { all_from: Instant },
}

/// What a press on it leads to.
pub enum Pressed {
    Stays,
    /// This is in the field from now on.
    Writes(String),
    Closes,
    NotThere,
}

impl Calendar {
    /// For the field of this number, which asks for a "date" or a "time" and has this value.
    pub fn open(field: u64, kind: &str, value: &str, closes: Closes) -> Self {
        let now = Zoned::now().datetime();
        let asks = if kind == "time" {
            Asks::Time(value.parse().unwrap_or(time(now.hour(), now.minute(), 0, 0)))
        } else {
            let chosen = value.parse().unwrap_or(now.date());
            Asks::Day { chosen, shown: chosen.first_of_month(), is_on_wheels: false }
        };
        Self { field, asks, closes }
    }

    /// As a page keeps it.
    pub fn value(&self) -> String {
        match self.asks {
            Asks::Day { chosen, .. } => chosen.to_string(),
            Asks::Time(time) => time.strftime("%H:%M").to_string(),
        }
    }

    /// Before anything of it is told, a simulator still tells of the page.
    pub fn is_there(&self) -> bool {
        const AHEAD: std::time::Duration = std::time::Duration::from_millis(150);
        !matches!(self.closes, Closes::Around { all_from } if Instant::now() + AHEAD < all_from)
    }

    pub fn elements(&self) -> Vec<Element> {
        let wheel = |id: u64, value: &str, x: f64| element(id, 39, traits::ADJUSTABLE | 1 << 19, "", value, [x, 294.0, 100.0, 291.0]);
        let mut all = Vec::new();
        match self.asks {
            Asks::Day { chosen, shown, is_on_wheels } => {
                let month = MONTHS[usize::from(shown.month().unsigned_abs()) - 1];
                let named = format!("{month} {}", shown.year());
                if is_on_wheels {
                    all.push(element(HEAD, 9, traits::BUTTON, "Yıl seçiciyi gizle", &named, [26.0, 260.0, 109.0, 38.0]));
                    all.extend([wheel(MONTH, month, 93.0), wheel(YEAR, &shown.year().to_string(), 205.0)]);
                } else {
                    all.push(element(HEAD, 9, traits::BUTTON | traits::ADJUSTABLE, "Ay", &named, [10.0, 260.0, 352.0, 38.0]));
                    let (first, today) = (shown.weekday().to_monday_zero_offset(), Zoned::now().date());
                    all.extend((1..=shown.days_in_month()).map(|day| {
                        let (at, on) = (first + day - 1, date(shown.year(), shown.month(), day));
                        let label = format!("{}{} {day}.{}.", if on == today { "Bugün, " } else { "" }, WEEKDAYS[usize::from(on.weekday().to_monday_zero_offset().unsigned_abs())], on.month());
                        let state = if on == chosen { traits::SELECTED } else { 0 };
                        element(DAYS + u64::from(day.unsigned_abs()), 75, traits::BUTTON | state, &label, "", [17.0 + 48.0 * f64::from(at % 7), 330.0 + 50.0 * f64::from(at / 7), 48.0, 50.0])
                    }));
                }
            }
            Asks::Time(time) => all.extend([wheel(HOUR, &format!("Saat {:02}", time.hour()), 152.0), wheel(MINUTE, &format!("{:02} dakika", time.minute()), 260.0)]),
        }
        let button = |id: u64, label: &str, x: f64| element(id, 9, traits::BUTTON, label, "", [x, 635.0, 60.0, 38.0]);
        match self.closes {
            Closes::ByButtons => all.into_iter().chain([button(RESET, "Sıfırla", 50.0), button(DONE, "Bitti", 300.0)]).collect(),
            Closes::Around { all_from } => {
                let around = element(AROUND, 9, traits::BUTTON, "açılır pencereyi kapat", "", [0.0, 0.0, WIDTH, HEIGHT]);
                let inside = if Instant::now() < all_from { Vec::new() } else { all };
                [vec![around], inside, vec![element(BAR, 9, traits::BUTTON, "Araç Çubuğu", "", [10.0, 635.0, 352.0, 38.0])]].concat()
            }
        }
    }

    pub fn press(&mut self, id: u64) -> Pressed {
        match (id, &mut self.asks) {
            (DONE | AROUND, _) => return Pressed::Closes,
            (BAR, _) => {}
            (RESET, _) => return Pressed::Writes(String::new()),
            (HEAD, Asks::Day { is_on_wheels, .. }) => *is_on_wheels = !*is_on_wheels,
            (day, Asks::Day { chosen, shown, is_on_wheels: false }) if (1..=shown.days_in_month().unsigned_abs().into()).contains(&day.wrapping_sub(DAYS)) => {
                *chosen = shown.saturating_add((day - DAYS - 1).cast_signed().days());
                return Pressed::Writes(self.value());
            }
            _ => return Pressed::NotThere,
        }
        Pressed::Stays
    }

    /// Goes on by one and says what is in the field then. `None` if nothing of that kind is there.
    pub fn turn(&mut self, id: u64, by: i32) -> Option<String> {
        match (id, &mut self.asks) {
            // the day that is chosen stays where it is
            (HEAD, Asks::Day { shown, is_on_wheels: false, .. }) => *shown = shown.saturating_add(by.months()),
            (MONTH | YEAR, Asks::Day { chosen, shown, is_on_wheels: true }) => {
                // a wheel of months goes round and leaves the year as it is
                let month = (shown.month() - 1 + by as i8).rem_euclid(12) + 1;
                *shown = if id == YEAR { shown.saturating_add(by.years()) } else { date(shown.year(), month, 1) };
                *chosen = date(shown.year(), shown.month(), chosen.day().min(shown.days_in_month()));
            }
            (HOUR | MINUTE, Asks::Time(chosen)) => {
                let (hour, minute) = (i32::from(chosen.hour()), i32::from(chosen.minute()));
                *chosen = if id == HOUR { time((hour + by).rem_euclid(24) as i8, minute as i8, 0, 0) } else { time(hour as i8, (minute + by).rem_euclid(60) as i8, 0, 0) };
            }
            _ => return None,
        }
        Some(self.value())
    }
}
