//! Whom the owner lets think for him. It is his Claude plan unless he chose somebody else, and nobody else is ever asked
//! in its place without him.

use std::fmt;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use super::schedule::month;
#[cfg(feature = "direct")]
use crate::language::{Both, Language, both};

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

pub(crate) const OPENAI: &str = "https://api.openai.com/v1";

impl Provider {
    pub const ALL: [Self; 7] = [Self::ClaudePlan, Self::ClaudeKey, Self::OpenAi, Self::Gemini, Self::OpenRouter, Self::Xai, Self::Ollama];

    /// Where its models are asked, up to and without "/chat/completions". `None` for Claude, which Claude Code asks.
    pub fn base(self) -> Option<&'static str> {
        match self {
            Self::ClaudePlan | Self::ClaudeKey => None,
            Self::OpenAi => Some(OPENAI),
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

/// What a limit of ours is for.
#[cfg(feature = "direct")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Request,
    Day,
}

#[cfg(feature = "direct")]
impl Span {
    pub fn name(self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::Day => "day",
        }
    }
}

/// What went wrong with a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// It answered with this status instead of an answer.
    Status(u16),
    /// Too many requests just now; waiting a little helps, this many seconds if it said so.
    Wait { seconds: Option<u64> },
    /// A limit of the day, the month or the plan; waiting a little does not help. Until when, if it said so.
    Limit { until: Option<Date> },
    /// No credit left to think with.
    NoCredit,
    Unreachable,
    /// It was reached and would not answer this, because a rule of its own stands against it.
    Declined,
    /// Its program is not on this Mac.
    Absent,
    /// It would have to be paid for, although the owner chose his plan.
    Costs,
    /// As much is spent as may be. That is a limit of ours and not of the provider's.
    #[cfg(feature = "direct")]
    Spent(Span),
    /// What was spent cannot be written down or read, so nothing more is.
    #[cfg(feature = "direct")]
    NotKept,
}

impl Trouble {
    /// For the log, which keeps the kind and the status and never the provider's own words.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Status(_) => "status",
            Self::Wait { .. } => "wait",
            Self::Limit { .. } => "limit",
            Self::NoCredit => "no_credit",
            Self::Unreachable => "unreachable",
            Self::Declined => "declined",
            Self::Absent => "absent",
            Self::Costs => "costs",
            #[cfg(feature = "direct")]
            Self::Spent(_) => "spent",
            #[cfg(feature = "direct")]
            Self::NotKept => "not_kept",
        }
    }

    /// Whether asking again in a moment may pass.
    pub fn may_pass(&self) -> bool {
        // a wait longer than anybody waits for his phone is not retried early against a closed window
        matches!(self, Self::Wait { seconds: None | Some(..=5) } | Self::Status(500..=599))
    }
}

/// What a refusal means, from the fields the providers document: `error.code`, `error.type`,
/// `error.details.error_code`, OpenRouter's `error.metadata.limit_source` and `resets_at`, Gemini's quota id and
/// retry delay, and the `retry-after` header. Where a provider documents nothing, the words of its English sentence
/// are all there is; those are read last and only for a limit that lasts.
pub fn refusal(status: u16, body: &str, retry_after: Option<u64>) -> Trouble {
    let mut fields: Vec<(String, String)> = Vec::new();
    fn gather(value: &serde_json::Value, fields: &mut Vec<(String, String)>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, value) in map {
                    if let Some(text) = value.as_str() {
                        fields.push((key.clone(), text.to_owned()));
                    }
                    gather(value, fields);
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| gather(item, fields)),
            _ => {}
        }
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        gather(&value, &mut fields);
    }
    let has = |names: &[&str], values: &[&str]| fields.iter().any(|(key, value)| names.contains(&key.as_str()) && values.contains(&value.as_str()));
    let field = |name: &str| fields.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone());
    let message = field("message").or_else(|| field("error")).unwrap_or_else(|| body.to_owned()).to_lowercase();
    let day = |text: &str| text.get(..10)?.parse::<Date>().ok();
    // Anthropic puts the day in its sentence only: "You will regain access on 2027-02-01 at 00:00 UTC"
    let until = field("resets_at").and_then(|text| day(&text)).or_else(|| day(message.split("regain access on ").nth(1)?));
    if has(&["code", "type", "error_type", "error_code"], &["credit_balance_exhausted", "payment_required", "billing_error"])
        || has(&["limit_source"], &["openrouter_credits"])
    {
        return Trouble::NoCredit;
    }
    let lasting = [
        "enforced_spend_limit_reached",
        "organization_spend_limit_exceeded",
        "project_spend_limit_exceeded",
        "api_key_spend_limit_exceeded",
        "organization_usage_limit_exceeded",
        "insufficient_quota",
        "quota_exceeded",
    ];
    if has(&["code", "type", "error_type", "error_code"], &lasting)
        || has(&["limit_source"], &["openrouter_guardrail_budget", "openrouter_workspace_budget", "openrouter_key_limit"])
        || fields.iter().any(|(key, value)| key == "quotaId" && value.contains("PerDay"))
    {
        return Trouble::Limit { until };
    }
    // words only, where nothing documented is sent: Ollama's and xAI's monthly limits, Claude Code's sentence
    if [429, 402, 403].contains(&status)
        && ["monthly usage limit", "usage limit exceeded", "monthly spending limit", "spend limit", "regain access"].iter().any(|words| message.contains(words))
    {
        return Trouble::Limit { until };
    }
    // Anthropic documents 402 for bills, but answers 400 when nothing is left (github.com/anthropics/anthropic-sdk-typescript/issues/618, read 2026-12-28)
    if ([429, 402, 403].contains(&status) && message.contains("used all available credits")) || ([400, 429, 402, 403].contains(&status) && message.contains("credit balance is too low")) {
        return Trouble::NoCredit;
    }
    if status == 402 && retry_after.is_none() {
        return Trouble::NoCredit;
    }
    if status == 429 || status == 402 {
        let delay = retry_after.or_else(|| field("retryDelay").and_then(|text| text.trim_end_matches('s').parse::<f64>().ok()).map(|seconds| seconds as u64));
        return match delay {
            Some(seconds) if seconds > 3600 => Trouble::Limit { until },
            seconds => Trouble::Wait { seconds },
        };
    }
    Trouble::Status(status)
}

/// Whether this is how Claude Code says that it was not allowed to answer. It has no code for that, only these sentences.
pub fn is_declined(why: &str) -> bool {
    ["safeguards flagged this message", "violate our Usage Policy"].iter().any(|words| why.contains(words))
}

/// The same for the owner, with what he can do about it.
pub fn explain(provider: Provider, trouble: Trouble) -> String {
    let (name, to) = (provider.name(), provider.dative());
    match trouble {
        Trouble::Costs => say!("Mac'teki Claude artık aboneliğinle çalışmıyor, para harcamamak için durdum. Terminal'de claude auth login yaz.", "Claude on your Mac no longer runs on your plan, so I stopped before it costs you money. Type claude auth login in Terminal."),
        #[cfg(feature = "direct")]
        Trouble::Spent(span) => spent(span).into(),
        #[cfg(feature = "direct")]
        Trouble::NotKept => NOT_KEPT.into(),
        Trouble::Absent => say!("Mac'inde Claude Code açılmıyor. Terminal'de claude yazıp çalıştığına bak.", "Claude Code doesn't open on your Mac. Type claude in Terminal and see whether it runs."),
        Trouble::Wait { seconds: Some(seconds) } => say!("{name} şu an çok istek aldığımı söylüyor. {seconds} saniye sonra yeniden dene.", "{name} says I'm asking too much right now. Try again in {seconds} seconds."),
        Trouble::Wait { seconds: None } => say!("{name} şu an çok istek aldığımı söylüyor. Biraz sonra yeniden dene.", "{name} says I'm asking too much right now. Try again in a moment."),
        Trouble::Limit { until: Some(until) } => {
            let month = month(until.month());
            say!("{name} hesabının limiti dolmuş, {} {month} {} yeniden açılacak. O güne kadar Ayarlar'da Beyin sayfasından başka birini seç.", "Your {name} account has reached its limit and opens again on {month} {}, {}. Until then, choose another one in Settings, on the Brain page.", until.day(), until.year())
        }
        Trouble::Limit { until: None } => {
            say!("{name} hesabının limiti dolmuş, biraz beklemek yetmez. Ayarlar'da Beyin sayfasından başka birini seç.", "Your {name} account has reached its limit, and waiting a little won't help. Choose another one in Settings, on the Brain page.")
        }
        Trouble::NoCredit => say!("{name} hesabında kullanılabilir bakiye yok. Sağlayıcının sayfasından bakiyene bak.", "Your {name} account has no credit left. Check your balance on the provider's site."),
        Trouble::Status(401 | 403) => say!("{name} anahtarını kabul etmedi. Ayarlar'da Beyin sayfasından anahtarına bak.", "{name} didn't accept your key. Check it in Settings, on the Brain page."),
        Trouble::Status(404) => say!("Seçtiğin modeli {name} artık vermiyor. Ayarlar'da Beyin sayfasından başka bir model seç.", "{name} no longer offers the model you chose. Choose another one in Settings, on the Brain page."),
        Trouble::Status(529) => say!("{name} şu an çok yoğun. Biraz sonra yeniden dene.", "{name} is very busy right now. Try again in a moment."),
        Trouble::Status(status) => say!("{name} isteği bitiremedi ({status}). Biraz sonra yeniden dene.", "{name} couldn't finish the request ({status}). Try again in a moment."),
        Trouble::Declined => say!("{name} kendi güvenlik kuralı yüzünden buna cevap vermedi. Başka sözlerle yeniden söyle.", "{name} didn't answer this because of its own safety rules. Say it again in other words."),
        Trouble::Unreachable if provider == Provider::Ollama => say!("Ollama Mac'inde çalışmıyor. Aç ve yeniden dene.", "Ollama isn't running on your Mac. Open it and try again."),
        Trouble::Unreachable => say!("{to} ulaşamadım. Mac'in internete bağlı mı?", "I couldn't reach {name}. Is your Mac online?"),
    }
}

#[cfg(feature = "direct")]
pub const NOT_KEPT: Both = both("Harcamayı kaydedemiyorum, o yüzden düşünmeyi durdurdum. Freefall'ı kapatıp yeniden aç.", "I can't write down what thinking costs, so I stopped. Close Freefall and open it again.");

/// The same as `explain` where no Mac is.
#[cfg(feature = "direct")]
pub fn explain_on_the_phone(provider: Provider, trouble: Trouble) -> String {
    match trouble {
        Trouble::Unreachable => say!("{} ulaşamadım. Telefonun internete bağlı mı?", "I couldn't reach {}. Is your phone online?", match Language::now() {
            Language::Turkish => provider.dative(),
            Language::English => provider.name(),
        }),
        trouble => explain(provider, trouble),
    }
}

/// The same for a limit of ours, whoever thinks.
#[cfg(feature = "direct")]
pub fn spent(span: Span) -> Both {
    match span {
        Span::Request => both("Bu iş için ayırdığın düşünme sınırına geldim, yarım kalmış olabilir. İşi parçalara bölüp tek tek söyle.", "I've reached the thinking limit you set for one request, so it may be half done. Split it up and tell me one part at a time."),
        Span::Day => both("Bugünkü düşünme sınırına geldim. Sınırı Beyin sayfasından yükseltebilirsin.", "I've reached today's thinking limit. You can raise it on the Brain page."),
    }
}

/// How much a model thinks before it answers. Less is faster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    None,
    Minimal,
    #[default]
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl Effort {
    /// Thoughts count as part of the answer, so whoever is to think more gets more room than these tokens.
    pub fn room(self, usual: u64) -> u64 {
        match self {
            Self::None | Self::Minimal | Self::Low => usual,
            Self::Medium => 2 * usual,
            Self::High | Self::Xhigh | Self::Max => 4 * usual,
        }
    }

    /// As every provider writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

/// A model that can do the work of this program, and how much it can be told to think. Empty: nobody knows of any, and then it is not told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    pub id: String,
    pub efforts: Vec<Effort>,
}

/// What can be chosen where the list of the provider does not say it. Claude: platform.claude.com, Effort, read 2026-12-29. The others share these three; a model that does not
/// think refuses them and is asked once more without.
pub fn efforts(provider: Provider, model: &str) -> Vec<Effort> {
    use Effort::{High, Low, Max, Medium, Xhigh};
    match provider {
        Provider::ClaudeKey | Provider::ClaudePlan if model.contains("haiku-4") => Vec::new(),
        Provider::ClaudeKey | Provider::ClaudePlan if model.contains("4-5") => vec![Low, Medium, High],
        Provider::ClaudeKey | Provider::ClaudePlan if model.contains("4-6") => vec![Low, Medium, High, Max],
        Provider::ClaudeKey | Provider::ClaudePlan => vec![Low, Medium, High, Xhigh, Max],
        _ => vec![Low, Medium, High],
    }
}

/// Parts of the names of models that write no text, listen, draw or are asked in another way than the others. Only OpenRouter says of each what it can do.
const OTHER_WORK: [&str; 18] = [
    "embedding", "whisper", "tts", "audio", "realtime", "transcribe", "moderation", "dall-e", "image", "imagen", "veo", "sora", "lyria", "video", "-live", "aqa", "babbage", "davinci",
];

/// Whether a model of this name can be talked to. OpenAI answers for its "codex" and "-pro" models in another interface only.
pub fn is_for_talking(provider: Provider, model: &str) -> bool {
    let is_other = OTHER_WORK.iter().any(|part| model.contains(part)) || model.ends_with("-instruct");
    !is_other && !(provider == Provider::OpenAi && (model.contains("codex") || model.ends_with("-pro") || model.contains("deep-research")))
}

/// Whom the owner chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub provider: Provider,
    pub model: String,
    /// Whether the model can be told how much to think.
    pub takes_effort: bool,
    /// How much it is to think about what he asks for. Files from before 2027-01-02 do not say it, and a service from before passes over it.
    #[serde(default)]
    pub effort: Effort,
}

impl Default for Choice {
    fn default() -> Self {
        Self { provider: Provider::ClaudePlan, model: SONNET.into(), takes_effort: true, effort: Effort::Low }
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
    fn trouble_says_who_and_what_to_do() {
        assert!(explain(Provider::ClaudePlan, Trouble::Declined).starts_with("Claude kendi güvenlik kuralı"));
        assert!(is_declined("API Error: Sonnet 5.6's safeguards flagged this message (https://example.com)") && !is_declined("API Error: Connection error."));
        assert_eq!(explain(Provider::OpenAi, Trouble::Unreachable), "OpenAI'ye ulaşamadım. Mac'in internete bağlı mı?");
        assert_eq!(explain(Provider::Gemini, Trouble::Status(401)), "Gemini anahtarını kabul etmedi. Ayarlar'da Beyin sayfasından anahtarına bak.");
        assert_eq!(explain(Provider::Ollama, Trouble::Unreachable), "Ollama Mac'inde çalışmıyor. Aç ve yeniden dene.");
    }

    #[test]
    fn a_limit_that_lasts_is_not_a_short_wait() {
        let said = |provider, status, body, retry_after| explain(provider, refusal(status, body, retry_after));
        // OpenAI names the monthly limit in a documented code, with an invented account in the message
        let monthly = r#"{"error":{"message":"org invented-account reached its limit","type":"insufficient_quota","code":"organization_spend_limit_exceeded"}}"#;
        assert!(said(Provider::OpenAi, 429, monthly, None).contains("limiti dolmuş"));
        assert!(!said(Provider::OpenAi, 429, monthly, None).contains("invented-account"));
        // a short wait, with the time it gave
        assert!(said(Provider::OpenAi, 429, r#"{"error":{"code":"slow_down"}}"#, Some(20)).contains("20 saniye"));
        // Anthropic's monthly cap carries the day in its sentence and no retry-after
        let cap = r#"{"type":"error","error":{"type":"rate_limit_error","message":"You will regain access on 2027-02-01 at 00:00 UTC.","details":{"error_code":"enforced_spend_limit_reached"}}}"#;
        assert!(said(Provider::ClaudeKey, 429, cap, None).contains("1 Şubat 2027"));
        // OpenRouter's budget says when it resets; its empty balance is no credit
        let budget = r#"{"error":{"code":403,"message":"budget","metadata":{"limit_source":"openrouter_key_limit","resets_at":"2027-02-01T00:00:00Z"}}}"#;
        assert!(said(Provider::OpenRouter, 403, budget, None).contains("1 Şubat 2027"));
        assert!(said(Provider::OpenRouter, 402, r#"{"error":{"code":402,"message":"Insufficient credits"}}"#, None).contains("kullanılabilir bakiye yok"));
        // Ollama documents no code for its monthly limit, only the sentence, with a name in it
        let ollama = r#"{"error":"you (invented-name) have reached your monthly usage limit"}"#;
        assert!(said(Provider::Ollama, 429, ollama, None).contains("limiti dolmuş"));
        assert!(!said(Provider::Ollama, 429, ollama, None).contains("invented-name"));
        // Gemini's daily quota and per-minute quota differ only in the quota id
        let daily = r#"{"error":{"code":429,"status":"RESOURCE_EXHAUSTED","details":[{"violations":[{"quotaId":"GenerateRequestsPerDay"}]}]}}"#;
        assert!(said(Provider::Gemini, 429, daily, None).contains("limiti dolmuş"));
        let minute = r#"{"error":{"code":429,"status":"RESOURCE_EXHAUSTED","details":[{"retryDelay":"53s"}]}}"#;
        assert!(said(Provider::Gemini, 429, minute, None).contains("53 saniye"));
        // a wrong key and an unknown model stay what they were
        assert!(said(Provider::Xai, 401, "{}", None).contains("anahtarını kabul etmedi"));
        assert!(said(Provider::OpenAi, 404, r#"{"error":{"code":"model_not_found"}}"#, None).contains("artık vermiyor"));
        assert!(!refusal(429, monthly, None).may_pass());
        assert!(refusal(429, "{}", Some(5)).may_pass());
    }
}
