//! What the owner has chosen in the app. The Mac keeps the last word, for planned work while the app is asleep.

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

use super::guard::Mode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Settings {
    pub mode: Mode,
    /// When `Mode::Full` ends. `None`: when the owner ends it.
    pub until: Option<DateTime>,
    /// Whether a request said to the locked phone may open it. Whoever holds the phone can say one.
    #[serde(default)]
    pub opens_when_asked: bool,
    /// The owner wants no Mac: the phone does everything by itself, and this Mac stays out of it, with its plans and jobs, until the app
    /// calls it back.
    #[serde(default)]
    pub works_alone: bool,
    /// He wants to see on the phone where something is pressed.
    #[serde(default)]
    pub shows_touches: bool,
}

impl Settings {
    pub fn mode(&self, now: DateTime) -> Mode {
        if self.mode == Mode::Full && self.until.is_some_and(|until| until <= now) { Mode::Smart } else { self.mode }
    }

    /// While nobody watches, nobody can stop a mistake.
    pub fn mode_for_plans(&self, now: DateTime) -> Mode {
        if self.mode(now) == Mode::Full { Mode::Smart } else { self.mode(now) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_permission_ends_by_itself() {
        let at = |text: &str| text.parse::<DateTime>().unwrap_or_default();
        let half_an_hour = Settings { mode: Mode::Full, until: Some(at("2026-12-25 10:30")), opens_when_asked: false, works_alone: false, shows_touches: false };
        assert_eq!(half_an_hour.mode(at("2026-12-25 10:29")), Mode::Full);
        assert_eq!(half_an_hour.mode(at("2026-12-25 10:30")), Mode::Smart);
        assert_eq!(half_an_hour.mode_for_plans(at("2026-12-25 10:00")), Mode::Smart);
        assert_eq!(Settings { mode: Mode::Full, until: None, opens_when_asked: false, works_alone: false, shows_touches: false }.mode(at("2027-12-25 10:30")), Mode::Full);
        assert_eq!(serde_json::from_str::<Settings>(r#"{"mode":"ask","until":null}"#).ok(), Some(Settings { mode: Mode::Ask, until: None, opens_when_asked: false, works_alone: false, shows_touches: false }));
    }
}
