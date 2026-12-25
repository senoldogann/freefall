//! Whom the owner lets think for him. It is his Claude plan unless he chose somebody else, and nobody else is ever asked
//! in its place without him.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// The plan this Mac is signed in with, through Claude Code.
    #[default]
    ClaudePlan,
    /// The same Claude, paid for by use.
    ClaudeKey,
    #[serde(rename = "openai")]
    OpenAi,
    Gemini,
    #[serde(rename = "openrouter")]
    OpenRouter,
    Xai,
    /// Models on this Mac, and those Ollama runs on its own servers.
    Ollama,
}

/// The one the instructions were written and tried with.
pub const SONNET: &str = "claude-sonnet-5-6";
const CLAUDES: [&str; 3] = [SONNET, "claude-haiku-5-5", "claude-opus-5-6"];

impl Provider {
    pub const ALL: [Self; 7] = [Self::ClaudePlan, Self::ClaudeKey, Self::OpenAi, Self::Gemini, Self::OpenRouter, Self::Xai, Self::Ollama];

    /// Where its models are asked, up to and without "/chat/completions". `None` for Claude, which Claude Code asks.
    pub fn base(self) -> Option<&'static str> {
        match self {
            Self::ClaudePlan | Self::ClaudeKey => None,
            Self::OpenAi => Some("https://api.openai.com/v1"),
            Self::Gemini => Some("https://generativelanguage.googleapis.com/v1beta/openai"),
            Self::OpenRouter => Some("https://openrouter.ai/api/v1"),
            Self::Xai => Some("https://api.grok.com/v1"),
            Self::Ollama => Some("http://localhost:11434/v1"),
        }
    }

    pub fn needs_key(self) -> bool {
        !matches!(self, Self::ClaudePlan | Self::Ollama)
    }

    /// The models that are known without asking.
    pub fn models(self) -> &'static [&'static str] {
        if self.base().is_none() { &CLAUDES } else { &[] }
    }

    /// The name for "to whom", as in "OpenAI'ye ulaşamadım".
    fn dative(self) -> &'static str {
        match self {
            Self::ClaudePlan | Self::ClaudeKey => "Claude'a",
            Self::OpenAi => "OpenAI'ye",
            Self::Gemini => "Gemini'ye",
            Self::OpenRouter => "OpenRouter'a",
            Self::Xai => "xAI'ye",
            Self::Ollama => "Ollama'ya",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::ClaudePlan | Self::ClaudeKey => "Claude",
            Self::OpenAi => "OpenAI",
            Self::Gemini => "Gemini",
            Self::OpenRouter => "OpenRouter",
            Self::Xai => "xAI",
            Self::Ollama => "Ollama",
        }
    }
}

/// What went wrong with a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// It answered with this status instead of an answer.
    Status(u16),
    Unreachable,
    /// Its program is not on this Mac.
    Absent,
    /// It would have to be paid for, although the owner chose his plan.
    Costs,
}

/// The same for the owner, with what he can do about it.
pub fn explain(provider: Provider, trouble: Trouble) -> String {
    let (name, to) = (provider.name(), provider.dative());
    match trouble {
        Trouble::Costs => "Mac'teki Claude artık aboneliğinle çalışmıyor, para harcamamak için durdum. Terminal'de claude auth login yaz.".into(),
        Trouble::Absent => "Mac'inde Claude Code açılmıyor. Terminal'de claude yazıp çalıştığına bak.".into(),
        Trouble::Status(401 | 403) => format!("{name} anahtarını kabul etmedi. Ayarlar'da Beyin sayfasından yenile."),
        Trouble::Status(402) => format!("{name} hesabında bakiye kalmamış."),
        Trouble::Status(404) => format!("{name} bu modeli tanımıyor. Ayarlar'da Beyin sayfasından başka bir model seç."),
        Trouble::Status(429) => format!("{name} şu an çok istek aldığımı söylüyor. Biraz sonra yeniden dene."),
        Trouble::Status(529) => format!("{name} şu an çok yoğun. Biraz sonra yeniden dene."),
        Trouble::Status(status) => format!("{name} hata verdi ({status}). Biraz sonra yeniden dene."),
        Trouble::Unreachable if provider == Provider::Ollama => "Ollama Mac'inde çalışmıyor. Aç ve yeniden dene.".into(),
        Trouble::Unreachable => format!("{to} ulaşamadım. Mac'in internete bağlı mı?"),
    }
}

/// Whom the owner chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub provider: Provider,
    pub model: String,
    /// Whether the model can be told to think only a little.
    pub takes_effort: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self { provider: Provider::ClaudePlan, model: SONNET.into(), takes_effort: true }
    }
}

/// A key. It is never printed, and nobody but its provider gets to see it.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: &str) -> Self {
        Self(text.trim().to_owned())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }

    /// Enough to tell one key from another.
    pub fn end(&self) -> String {
        let count = self.0.chars().count();
        if count < 12 { String::new() } else { self.0.chars().skip(count - 4).collect() }
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a key")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_never_printed() {
        let key = Secret::new(" sk-1234567890abcd\n");
        assert_eq!(format!("{key:?}"), "a key");
        assert_eq!((key.reveal(), key.end().as_str()), ("sk-1234567890abcd", "abcd"));
        assert_eq!(Secret::new("short").end(), "");
    }

    #[test]
    fn the_plan_is_what_one_gets_without_choosing() {
        assert_eq!(serde_json::to_string(&Choice::default()).ok().as_deref(), Some(r#"{"provider":"claude_plan","model":"claude-sonnet-5-6","takes_effort":true}"#));
        for provider in Provider::ALL {
            assert_eq!(provider.models().is_empty(), provider.base().is_some());
        }
    }

    #[test]
    fn trouble_says_who_and_what_to_do() {
        assert_eq!(explain(Provider::OpenAi, Trouble::Unreachable), "OpenAI'ye ulaşamadım. Mac'in internete bağlı mı?");
        assert_eq!(explain(Provider::Gemini, Trouble::Status(401)), "Gemini anahtarını kabul etmedi. Ayarlar'da Beyin sayfasından yenile.");
        assert_eq!(explain(Provider::Ollama, Trouble::Unreachable), "Ollama Mac'inde çalışmıyor. Aç ve yeniden dene.");
    }
}
