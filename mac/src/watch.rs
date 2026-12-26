//! Looking at a page until it has changed or come to rest.
//!
//! Next to the phone every look is cheap, and whoever waits looks again and again. Over mobile data each look is a round trip, so there the
//! phone does the waiting and answers once (`crate::alone`).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use crate::ax::{self, AxError};
use crate::core::screen::{self, Screen};
use crate::ports::Device;

/// What a look waits for, and no longer than that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Not,
    /// Something else is to be read than on the page from before.
    ForChange(Duration),
    /// Two looks in a row read much the same, and nothing is loading.
    ForRest(Duration),
}

/// The same on its way to the phone, which has not kept the page from before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "until", rename_all = "snake_case")]
pub enum Until {
    Now,
    Change { unlike: u64, ms: u64 },
    Rest { ms: u64 },
}

impl Until {
    pub fn of(wait: Wait, last: &Screen) -> Self {
        let ms = |time: Duration| u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        match wait {
            Wait::Not => Self::Now,
            Wait::ForChange(time) => Self::Change { unlike: digest(last), ms: ms(time) },
            Wait::ForRest(time) => Self::Rest { ms: ms(time) },
        }
    }
}

pub struct Looked {
    pub screen: Screen,
    /// It was seen to hold still. If not, that is not known.
    pub is_still: bool,
}

/// The same number for pages that read the same (`screen::reads_the_same`), on the Mac and on the phone.
fn digest(screen: &Screen) -> u64 {
    // FNV-1a: what the standard library hashes with may be another thing in another build
    let mut number = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |text: &str| {
        for byte in text.bytes().chain([0xff]) {
            number = (number ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    add(&screen.app);
    add(if screen.return_key.is_some() { "keyboard" } else { "" });
    for item in &screen.items {
        add(item.role.name());
        add(&item.text());
        add(if item.is_selected { "selected" } else { "" });
    }
    number
}

/// Looks until that is so. An app that is just starting has nothing to show yet, which is waited for as well.
pub async fn look_until(phone: &impl Device, owner: &str, last: &Screen, until: &Until) -> Result<Looked, AxError> {
    let start = Instant::now();
    let is_over = |ms: u64| start.elapsed() >= Duration::from_millis(ms);
    let mut before: Option<Screen> = None;
    loop {
        let screen = match phone.read_front(owner, before.as_ref().unwrap_or(last)).await {
            Err(AxError::Refused { .. }) if matches!(until, Until::Change { ms, .. } | Until::Rest { ms } if !is_over(*ms)) => {
                tokio::time::sleep(Duration::from_millis(20)).await;
                continue;
            }
            screen => screen?,
        };
        let is_still = before.as_ref().is_some_and(|before| !screen.is_loading && !screen.items.is_empty() && screen::reads_much_the_same(&screen, before));
        let is_done = match until {
            Until::Now => true,
            Until::Change { unlike, ms } => digest(&screen) != *unlike || is_over(*ms),
            Until::Rest { ms } => is_still || is_over(*ms),
        };
        if is_done {
            return Ok(Looked { screen, is_still });
        }
        before = Some(screen);
    }
}

/// Waits until an app that was opened is in front. An app that is just leaving must not be read: iOS puts it to sleep in
/// the middle of an answer, and everybody behind it waits ten seconds (seen on the phone 2026-12-25).
pub async fn arrive(phone: &impl Device, process: i64) {
    let start = Instant::now();
    while ax::front_app(phone.eyes()).await.ok().map(|app| app.pid) != Some(process) && start.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
