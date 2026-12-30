//! The language in which the owner reads and hears: that of the app, as iOS has chosen it. The app tells it with every request, and it holds for whatever is done for that
//! request. The service on the Mac is told once, with his other settings, and speaks so from then on, also in planned work.
//!
//! Both texts always stand together, in `say!` or in a `Both`, so that whoever changes one has the other before him, and one alone does not compile.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    /// An app that tells none is from before there was English.
    #[default]
    #[serde(rename = "tr")]
    Turkish,
    #[serde(rename = "en")]
    English,
}

tokio::task_local! {
    static SPOKEN: Language;
}

/// What holds where no request tells its own.
static IS_ENGLISH: AtomicBool = AtomicBool::new(false);

impl Language {
    pub fn now() -> Self {
        SPOKEN.try_with(|language| *language).unwrap_or_else(|_| if IS_ENGLISH.load(Ordering::Relaxed) { Self::English } else { Self::Turkish })
    }

    /// For the whole program, from now on. Only the service on the Mac does this; an app on the phone tells it with every request.
    pub fn becomes_usual(self) {
        IS_ENGLISH.store(self == Self::English, Ordering::Relaxed);
    }

    /// What is spawned on the way does not know of it and has to be told anew.
    pub async fn during<F: Future>(self, work: F) -> F::Output {
        SPOKEN.scope(self, work).await
    }

    pub fn within<T>(self, work: impl FnOnce() -> T) -> T {
        SPOKEN.sync_scope(self, work)
    }

    /// As the model is told.
    pub fn name(self) -> &'static str {
        match self {
            Self::Turkish => "Turkish",
            Self::English => "English",
        }
    }
}

/// A text without anything to put in, such as one with a name of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Both {
    pub turkish: &'static str,
    pub english: &'static str,
}

pub const fn both(turkish: &'static str, english: &'static str) -> Both {
    Both { turkish, english }
}

impl Both {
    pub fn now(self) -> &'static str {
        match Language::now() {
            Language::Turkish => self.turkish,
            Language::English => self.english,
        }
    }
}

impl fmt::Display for Both {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.now())
    }
}

impl From<Both> for String {
    fn from(text: Both) -> Self {
        text.now().to_owned()
    }
}

/// First Turkish, then English, both as in `format!`: `say!("{app} açılıyor", "Opening {app}")`.
#[macro_export]
macro_rules! say {
    ($turkish:literal, $english:literal $(, $value:expr)* $(,)?) => {
        match $crate::language::Language::now() {
            $crate::language::Language::Turkish => format!($turkish $(, $value)*),
            $crate::language::Language::English => format!($english $(, $value)*),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const YES: Both = both("Evet", "Yes");

    #[test]
    fn nobody_has_told_and_it_is_turkish() {
        let app = "Clock";
        assert_eq!((Language::now(), String::from(YES), say!("{app} açılıyor", "Opening {app}")), (Language::Turkish, "Evet".into(), "Clock açılıyor".into()));
        assert_eq!(Language::English.within(|| (String::from(YES), say!("{} açılıyor", "Opening {}", app))), ("Yes".into(), "Opening Clock".into()));
    }

    #[tokio::test]
    async fn each_request_has_its_own() {
        let told = |language: Language| language.during(async { tokio::task::yield_now().await; YES.now() });
        assert_eq!(tokio::join!(told(Language::English), told(Language::Turkish), async { YES.now() }), ("Yes", "Evet", "Evet"));
    }
}
