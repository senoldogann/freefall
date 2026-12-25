//! Whether the phone is locked, opening it with the passcode, and locking it.

use std::time::Duration;

use idevice::lockdown::LockdownClient;
use idevice::RsdService;

use super::keys::key;
use super::{Phone, PhoneError, from};
use crate::ax::{self, Act, ObjectRef};

/// iOS shows the keypad only a while after the keyboard has gone.
const KEYPAD_ARRIVES: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlocking {
    Open,
    /// The passcode was typed and the phone stayed locked.
    Refused,
    /// The phone never asked for it, so nothing was typed.
    NoKeypad,
}

impl Phone {
    /// Whether iOS wants the passcode before it lets anyone in.
    pub async fn ask_whether_locked(&mut self) -> Result<bool, PhoneError> {
        let mut settings = LockdownClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(from("lock state"))?;
        let state = settings.get_value(Some("PasswordProtected"), None).await.map_err(from("lock state"))?;
        let is_locked = state.as_boolean().unwrap_or(true);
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
        // one key wakes the phone, the next one asks for the passcode
        self.press_keys(&[&[key::SPACE]]).await?;
        tokio::time::sleep(Duration::from_millis(600)).await;
        self.press_keys(&[&[key::SPACE]]).await?;
        let Some(keys) = self.wait_for_keypad(passcode).await? else {
            // Face ID may have been faster
            return Ok(if self.ask_whether_locked().await? { Unlocking::NoKeypad } else { Unlocking::Open });
        };
        for key in keys {
            ax::act(self.eyes(), key, Act::Press).await?;
        }
        for _ in 0..12 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if !self.ask_whether_locked().await? {
                return Ok(Unlocking::Open);
            }
        }
        Ok(Unlocking::Refused)
    }

    /// The keys to press for `passcode`, once the keypad is on the screen.
    async fn wait_for_keypad(&self, passcode: &str) -> Result<Option<Vec<ObjectRef>>, PhoneError> {
        let start = std::time::Instant::now();
        while start.elapsed() < KEYPAD_ARRIVES {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let Ok(root) = ax::front_app(self.eyes()).await else { continue };
            let Ok(elements) = ax::walk(self.eyes(), root).await else { continue };
            let key = |digit: char| elements.iter().find(|element| element.label == digit.to_string() && element.children.is_empty()).map(|element| element.object);
            // The field says "0 / 6 değer girildi". Digits somebody left there would make a wrong passcode of the right one.
            let is_empty = !elements.iter().any(|element| element.value.starts_with(|first: char| ('1'..='9').contains(&first)));
            // all ten have to be there, or it is something else with numbers on it
            if is_empty && ('0'..='9').all(|digit| key(digit).is_some()) {
                return Ok(passcode.chars().map(key).collect());
            }
        }
        Ok(None)
    }

    /// Puts the phone to sleep.
    pub async fn lock(&mut self) -> Result<(), PhoneError> {
        self.lock = None;
        self.press_keys(&[&[key::COMMAND, key::CONTROL, key::Q]]).await
    }
}
