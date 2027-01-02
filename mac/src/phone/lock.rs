//! Whether the phone is locked, opening it with the passcode, and locking it.

use std::time::{Duration, Instant};

use idevice::RsdService;
use idevice::lockdown::LockdownClient;
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use tracing::info;

use super::command::close_later;
use super::keys::{Keyboard, key};
use super::{Phone, PhoneError, from};
use crate::way::Route;
use crate::ax::{self, Act, Element, ObjectRef};

/// For all steps from a dark screen to the keypad.
const KEYPAD_ARRIVES: Duration = Duration::from_secs(12);

/// So long after a key the next one is pressed. While the screen is still lighting up a key does nothing, and one that comes while iOS looks for a face does no
/// harm: the keypad is there 2.2 s after that look began, with keys in between and without (2026-12-31, iOS 27.2).
const STEP_TIME: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlocking {
    Open,
    /// The passcode was typed and the phone stayed locked.
    Refused,
    /// The phone never asked for it, so nothing was typed.
    NoKeypad,
}

/// The keys from 0 to 9, if all ten are there and nothing was typed yet.
fn empty_keypad(elements: &[Element]) -> Option<[ObjectRef; 10]> {
    // The field says "0 / 6 değer girildi". Digits somebody left there would make a wrong passcode of the right one.
    if elements.iter().any(|element| element.value.starts_with(|first: char| ('1'..='9').contains(&first))) {
        return None;
    }
    let key = |digit: char| elements.iter().find(|element| element.label == digit.to_string() && element.children.is_empty()).map(|element| element.object);
    // all ten have to be there, or it is something else with numbers on it
    ('0'..='9').map(key).collect::<Option<Vec<ObjectRef>>>()?.try_into().ok()
}

async fn ask(tunnel: &mut AdapterHandle, services: &mut RsdHandshake) -> Result<bool, PhoneError> {
    let mut settings = LockdownClient::connect_rsd(tunnel, services).await.map_err(from("lock state"))?;
    let state = settings.get_value(Some("PasswordProtected"), None).await.map_err(from("lock state"))?;
    Ok(state.as_boolean().unwrap_or(true))
}

/// As `Phone::ask_whether_locked`, for whoever has to know it while the phone is at something else: each question has a connection of its own.
pub async fn is_locked(mut route: Route) -> Result<bool, PhoneError> {
    ask(&mut route.tunnel, &mut route.services).await
}

/// A locked phone that is to show its keypad.
trait Dark {
    async fn is_locked(&mut self) -> Result<bool, PhoneError>;
    async fn press(&mut self) -> Result<(), PhoneError>;
    /// The empty keypad, if it comes within the time of one step.
    async fn keypad(&mut self) -> Option<[ObjectRef; 10]>;
    /// Whether whoever reads the screen has gone. One that was stuck is ended (`reader::Guard`), and nobody else opens the next one while this goes on.
    fn is_blind(&self) -> bool;
    async fn see_again(&mut self) -> Result<(), PhoneError>;
}

/// One key lights the screen up, the next has iOS look for a face, and then the keypad comes by itself. How many it takes depends on
/// how the phone was resting, and on the keypad itself the key does nothing. With a keyboard of its own for each key it took 6.4 to 12.4 s (2026-12-31).
async fn wake(phone: &mut impl Dark) -> Result<Option<[ObjectRef; 10]>, PhoneError> {
    let (mut start, mut sees_again) = (tokio::time::Instant::now(), false);
    // in an open phone the key would land in whatever the owner is writing
    while start.elapsed() < KEYPAD_ARRIVES && phone.is_locked().await? {
        // the keypad stood there unseen for ten seconds, and a plan for twenty past eight was not done (2027-01-02)
        if !sees_again && phone.is_blind() {
            phone.see_again().await?;
            (start, sees_again) = (tokio::time::Instant::now(), true);
        }
        phone.press().await?;
        if let Some(keypad) = phone.keypad().await {
            return Ok(Some(keypad));
        }
    }
    Ok(None)
}

struct Waking<'a> {
    phone: &'a mut Phone,
    keyboard: Keyboard,
}

impl Dark for Waking<'_> {
    async fn is_locked(&mut self) -> Result<bool, PhoneError> {
        self.phone.ask_whether_locked().await
    }

    async fn press(&mut self) -> Result<(), PhoneError> {
        self.keyboard.press(&[&[key::SPACE]]).await
    }

    async fn keypad(&mut self) -> Option<[ObjectRef; 10]> {
        let start = Instant::now();
        while start.elapsed() < STEP_TIME {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let Ok(root) = ax::front_app(self.phone.eyes()).await else { continue };
            let Ok(elements) = ax::walk(self.phone.eyes(), root).await else { continue };
            if let Some(keypad) = empty_keypad(&elements) {
                return Some(keypad);
            }
        }
        None
    }

    fn is_blind(&self) -> bool {
        !self.phone.eyes().is_open()
    }

    async fn see_again(&mut self) -> Result<(), PhoneError> {
        self.phone.reopen_eyes().await
    }
}

impl Phone {
    /// Whether iOS wants the passcode before it lets anyone in.
    pub async fn ask_whether_locked(&mut self) -> Result<bool, PhoneError> {
        let is_locked = ask(&mut self.route.tunnel, &mut self.route.services).await?;
        self.lock = Some(is_locked);
        Ok(is_locked)
    }

    /// The same without asking again, as long as the phone has not said that it changed. For somebody who is waiting.
    pub async fn is_locked(&mut self) -> Result<bool, PhoneError> {
        match self.lock {
            Some(is_locked) => Ok(is_locked),
            None => self.ask_whether_locked().await,
        }
    }

    /// Call when the phone tells `LOCK_CHANGED`.
    pub fn forget_lock(&mut self) {
        self.lock = None;
    }

    /// Wakes the phone and types the passcode, once: a wrong one must not lock the owner out.
    pub async fn unlock(&mut self, passcode: &str) -> Result<Unlocking, PhoneError> {
        if !self.ask_whether_locked().await? {
            return Ok(Unlocking::Open);
        }
        let begun = Instant::now();
        let ms = || begun.elapsed().as_millis() as u64;
        let Some(keypad) = self.ask_for_passcode().await? else {
            // Face ID may have been faster
            return Ok(if self.ask_whether_locked().await? { Unlocking::NoKeypad } else { Unlocking::Open });
        };
        let place = |digit: char| digit.to_digit(10).and_then(|digit| keypad.get(digit as usize)).copied();
        let Some(keys) = passcode.chars().map(place).collect::<Option<Vec<ObjectRef>>>() else { return Ok(Unlocking::NoKeypad) };
        let keypad_ms = ms();
        for key in keys {
            ax::act(self.eyes(), key, Act::Press).await?;
        }
        let typed_ms = ms() - keypad_ms;
        for _ in 0..12 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if !self.ask_whether_locked().await? {
                info!(keypad_ms, typed_ms, open_ms = ms() - keypad_ms - typed_ms, "opened with the passcode");
                return Ok(Unlocking::Open);
            }
        }
        Ok(Unlocking::Refused)
    }

    /// Presses a key until iOS shows its keypad, and gives the keys from 0 to 9. `None` if it did not come or the phone is open.
    pub async fn ask_for_passcode(&mut self) -> Result<Option<[ObjectRef; 10]>, PhoneError> {
        let keyboard = self.attach_keyboard().await?;
        let mut waking = Waking { phone: self, keyboard };
        let keypad = wake(&mut waking).await;
        close_later(waking.keyboard);
        keypad
    }

    /// Puts the phone to sleep.
    pub async fn lock(&mut self) -> Result<(), PhoneError> {
        self.lock = None;
        self.press_keys(&[&[key::COMMAND, key::CONTROL, key::Q]]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::blank;

    fn key(id: u64) -> ObjectRef {
        ObjectRef { pid: 1, id, is_app: false }
    }

    fn element(number: u64, label: &str, value: &str) -> Element {
        Element { depth: 1, label: label.into(), value: value.into(), kind: 9, ..blank(key(number)) }
    }

    /// Whoever reads the screen of this one is stuck and ended in the middle. The keypad is there after two keys, for whoever can see it.
    struct Stuck {
        keys: usize,
        is_blind: bool,
        /// How often a new reader gets stuck as well.
        again: usize,
    }

    impl Dark for Stuck {
        async fn is_locked(&mut self) -> Result<bool, PhoneError> {
            Ok(true)
        }

        async fn press(&mut self) -> Result<(), PhoneError> {
            self.keys += 1;
            Ok(())
        }

        async fn keypad(&mut self) -> Option<[ObjectRef; 10]> {
            tokio::time::sleep(STEP_TIME).await;
            (self.keys >= 2 && !self.is_blind).then(|| std::array::from_fn(|digit| key(digit as u64)))
        }

        fn is_blind(&self) -> bool {
            self.is_blind
        }

        async fn see_again(&mut self) -> Result<(), PhoneError> {
            self.is_blind = self.again > 0;
            self.again = self.again.saturating_sub(1);
            Ok(())
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_keypad_that_nobody_could_see_is_looked_for_with_new_eyes() {
        let begun = tokio::time::Instant::now();
        let mut phone = Stuck { keys: 0, is_blind: true, again: 0 };
        assert!(wake(&mut phone).await.expect("it answers").is_some() && begun.elapsed() < Duration::from_secs(2));
        // and if that does not help either it comes to an end
        let mut phone = Stuck { keys: 0, is_blind: true, again: usize::MAX };
        assert!(wake(&mut phone).await.expect("it answers").is_none());
    }

    #[test]
    fn only_a_whole_and_empty_keypad_is_typed_on() {
        let page = |digits: std::ops::RangeInclusive<u64>, field: &str| {
            let keys = digits.map(|digit| element(digit, &digit.to_string(), ""));
            keys.rev().chain([element(99, "", field)]).collect::<Vec<_>>()
        };
        let keys = empty_keypad(&page(0..=9, "0 / 6 değer girildi")).expect("a keypad");
        assert_eq!(keys, std::array::from_fn(|digit| key(digit as u64)));
        // somebody began to type, or it is something else with numbers on it
        assert_eq!(empty_keypad(&page(0..=9, "2 / 6 değer girildi")), None);
        assert_eq!(empty_keypad(&page(1..=9, "")), None);
    }
}
