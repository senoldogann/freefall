//! How loud and how bright: what has a button for more and one for less.

use crate::core::command::Button;

/// iOS knows so many steps between nothing and all of it.
const STEPS: u32 = 16;
/// Whoever says "louder" wants to notice it.
const NUDGE: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Up,
    Down,
    Percent(u32),
}

pub fn read(text: &str) -> Option<Level> {
    match text.trim().trim_matches('"') {
        "up" => Some(Level::Up),
        "down" => Some(Level::Down),
        number => number.trim_matches(['%', ' ']).parse().ok().filter(|percent| *percent <= 100).map(Level::Percent),
    }
}

/// The presses that lead there. Nobody can ask the phone where it stands now, so for a number it goes down to nothing first:
/// the other way round it would be loud for a moment.
pub fn presses(level: Level, up: Button, down: Button) -> Vec<(Button, u32)> {
    match level {
        Level::Up => vec![(up, NUDGE)],
        Level::Down => vec![(down, NUDGE)],
        Level::Percent(percent) => [(down, STEPS), (up, (percent * STEPS + 50) / 100)].into_iter().filter(|(_, times)| *times > 0).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_reached_from_below() {
        let (up, down) = (Button::VolumeUp, Button::VolumeDown);
        let to = |text: &str| read(text).map(|level| presses(level, up, down));
        assert_eq!(to("up"), Some(vec![(up, 3)]));
        assert_eq!(to("50"), Some(vec![(down, 16), (up, 8)]));
        assert_eq!(to("%100"), Some(vec![(down, 16), (up, 16)]));
        assert_eq!(to("0"), Some(vec![(down, 16)]));
        assert_eq!((to("101"), to("yarım"), to("")), (None, None, None));
    }
}
