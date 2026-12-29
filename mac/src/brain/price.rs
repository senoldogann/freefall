//! What Claude costs when he is asked with a key. Only a Claude whose price stands here can be asked.

use anthropic::types::messages::Usage;

/// Of one token, in billionths of a dollar: a dollar for a million tokens is 1,000. Every price of the page is a whole number so.
#[derive(Debug, Clone, Copy)]
struct Price {
    input: u64,
    /// Into the cache, for five minutes.
    write: u64,
    read: u64,
    answer: u64,
}

/// One search on the internet, whatever comes of it: $10 for a thousand. One that failed costs nothing, and the server does not count it.
pub(super) const SEARCH: u64 = 10_000_000;

#[derive(Debug, Clone, Copy)]
pub(super) struct Prices {
    usual: Price,
    /// For a question of more than so many tokens, and for the answer to it.
    long: Option<(u64, Price)>,
}

/// In the order of the page (platform.claude.com, about-claude/pricing, read 2026-12-28), which has no tax in it. The server works "global" at these
/// prices and in the USA only at a tenth more, so `ask` says where.
const TABLE: [(&str, Prices); 3] = [
    ("claude-opus-5-6", Prices { usual: Price { input: 4_000, write: 5_000, read: 200, answer: 20_000 }, long: None }),
    ("claude-sonnet-5-6", Prices { usual: Price { input: 2_000, write: 2_500, read: 100, answer: 10_000 }, long: None }),
    ("claude-haiku-5-5", Prices { usual: Price { input: 100, write: 125, read: 10, answer: 500 }, long: Some((100_000, Price { input: 500, write: 625, read: 50, answer: 2_500 })) }),
];

/// For a model whose price nobody here knows, that of the dearest one in the table. An estimate, and the page says so. Nothing is free because its price is unknown.
pub(super) const UNKNOWN: Prices = Prices { usual: Price { input: 4_000, write: 5_000, read: 200, answer: 20_000 }, long: None };

/// What an answer of another provider has cost, by the `usage` at the end of its stream. xAI and OpenRouter tell the sum themselves; else it is reckoned from the tokens.
/// `None` if nothing of that is in it.
pub(super) fn told(usage: &serde_json::Value) -> Option<u64> {
    // ten thousand million ticks are a dollar (docs.grok.com, chat completions, read 2026-12-28)
    if let Some(ticks) = usage["cost_in_usd_ticks"].as_u64().filter(|ticks| *ticks > 0) {
        return Some(ticks.div_ceil(10));
    }
    // "in credits" (openrouter.ai/docs, usage accounting, read 2026-12-28). That a credit is a dollar is a guess. With a key of his own behind OpenRouter somebody else
    // takes the money, and this is not the sum
    let is_by_another = usage["is_byok"].as_bool() == Some(true);
    if let Some(credits) = usage["cost"].as_f64().filter(|credits| credits.is_finite() && *credits > 0.0 && !is_by_another) {
        return Some((credits * 1e9).ceil() as u64);
    }
    estimate(usage["prompt_tokens"].as_u64()?, usage["completion_tokens"].as_u64()?, usage["total_tokens"].as_u64())
}

/// The two HTTP interfaces name their input and output tokens differently.
pub(super) fn estimate(question: u64, answer: u64, total: Option<u64>) -> Option<u64> {
    // Gemini counts what it thought into the total only, as far as is known
    let answer = answer.max(total.unwrap_or_default().saturating_sub(question));
    // nonsense counts as nothing told, and then all that is held is spent
    question.checked_mul(UNKNOWN.usual.input)?.checked_add(answer.checked_mul(UNKNOWN.usual.answer)?).filter(|cost| *cost > 0)
}

impl Prices {
    /// Under which name of the table this model of the list is asked. The list may name it with its day.
    pub(super) fn name(listed: &str) -> Option<&'static str> {
        let is_day = |rest: &str| rest.strip_prefix('-').is_some_and(|day| day.len() == 8 && day.bytes().all(|byte| byte.is_ascii_digit()));
        TABLE.iter().map(|(name, _)| *name).find(|name| listed.strip_prefix(name).is_some_and(|rest| rest.is_empty() || is_day(rest)))
    }

    pub(super) fn of(model: &str) -> Option<Self> {
        TABLE.iter().find(|(name, _)| *name == model).map(|(_, prices)| *prices)
    }

    /// What is read from the cache counts for the length, too.
    fn at(&self, question: u64) -> Price {
        match self.long {
            Some((usual, price)) if question > usual => price,
            _ => self.usual,
        }
    }

    /// The most that a question of so many tokens can cost: all of it goes into the cache.
    pub(super) fn question(&self, tokens: u64) -> u64 {
        tokens * self.at(tokens).write
    }

    /// One token of the answer to a question of so many.
    pub(super) fn answer(&self, question: u64) -> u64 {
        self.at(question).answer
    }

    pub(super) fn cost(&self, usage: &Usage) -> u64 {
        let [input, write, read] = read(usage);
        let price = self.at(input + write + read);
        input * price.input + write * price.write + read * price.read + written(usage) * price.answer + searches(usage) * SEARCH
    }
}

/// Fresh, into the cache and from it.
fn read(usage: &Usage) -> [u64; 3] {
    [Some(usage.input_tokens), usage.cache_creation_input_tokens, usage.cache_read_input_tokens].map(|tokens| tokens.and_then(|tokens| u64::try_from(tokens).ok()).unwrap_or_default())
}

fn written(usage: &Usage) -> u64 {
    u64::try_from(usage.output_tokens).unwrap_or_default()
}

/// How often the internet was searched.
pub(super) fn searches(usage: &Usage) -> u64 {
    usage.server_tool_use.as_ref().and_then(|tools| u64::try_from(tools.web_search_requests).ok()).unwrap_or_default()
}

/// So long is a talk with this answer at its end.
pub(super) fn length(usage: &Usage) -> u64 {
    read(usage).iter().sum::<u64>() + written(usage)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::purse::{DOLLAR, Limits, Purse};
    use super::*;
    use crate::core::provider::Provider;

    fn usage(input: u64, write: u64, read: u64, answer: u64) -> Usage {
        let told = json!({ "input_tokens": input, "cache_creation_input_tokens": write, "cache_read_input_tokens": read, "output_tokens": answer });
        serde_json::from_value(told).expect("numbers")
    }

    #[test]
    fn a_million_tokens_cost_what_the_page_says() {
        const MILLION: u64 = 1_000_000;
        // in thousandths of a dollar
        let each = |model: &str| [usage(MILLION, 0, 0, 0), usage(0, MILLION, 0, 0), usage(0, 0, MILLION, 0), usage(0, 0, 0, MILLION)].map(|usage| Prices::of(model).expect("a price").cost(&usage) / (DOLLAR / 1_000));
        assert_eq!(each("claude-sonnet-5-6"), [2_000, 2_500, 100, 10_000]);
        assert_eq!(each("claude-opus-5-6"), [4_000, 5_000, 200, 20_000]);
        // so many tokens are a long question, but an answer alone is none
        assert_eq!(each("claude-haiku-5-5"), [500, 625, 50, 500]);
    }

    #[test]
    fn another_provider_is_believed_what_it_says_and_never_free() {
        assert_eq!(told(&json!({ "prompt_tokens": 10, "completion_tokens": 5, "cost_in_usd_ticks": 10_000_000_000_u64 })), Some(DOLLAR));
        assert_eq!(told(&json!({ "prompt_tokens": 10, "completion_tokens": 5, "cost": 0.25 })), Some(DOLLAR / 4));
        assert_eq!(told(&json!({ "prompt_tokens": 1_000, "completion_tokens": 100, "total_tokens": 1_300 })), Some(1_000 * 4_000 + 300 * 20_000));
        assert_eq!(told(&json!({ "prompt_tokens": 1_000, "completion_tokens": 100, "cost": -1.0 })), Some(1_000 * 4_000 + 100 * 20_000));
        assert_eq!((told(&json!({})), told(&json!(null))), (None, None));
        // somebody else is paid, or nobody knows
        let tokens = Some(1_000 * 4_000 + 100 * 20_000);
        for free in [json!({ "cost": 0 }), json!({ "cost_in_usd_ticks": 0 }), json!({ "cost": 0.0001, "is_byok": true })] {
            let mut usage = free;
            (usage["prompt_tokens"], usage["completion_tokens"]) = (json!(1_000), json!(100));
            assert_eq!(told(&usage), tokens, "{usage}");
        }
        assert_eq!(told(&json!({ "prompt_tokens": 0, "completion_tokens": 0 })), None);
        assert_eq!(told(&json!({ "prompt_tokens": u64::MAX, "completion_tokens": 1_000 })), None);
        let dearest = TABLE.iter().map(|(_, prices)| prices.usual.answer).max();
        assert_eq!(Some(UNKNOWN.usual.answer), dearest);
    }

    #[test]
    fn a_long_question_costs_more_from_its_first_token() {
        let haiku = Prices::of("claude-haiku-5-5").expect("a price");
        assert_eq!(haiku.cost(&usage(1_000, 9_000, 90_000, 10)), 1_000 * 100 + 9_000 * 125 + 90_000 * 10 + 10 * 500);
        assert_eq!(haiku.cost(&usage(1_001, 9_000, 90_000, 10)), 1_001 * 500 + 9_000 * 625 + 90_000 * 50 + 10 * 2_500);
    }

    #[test]
    fn every_claude_that_can_be_chosen_has_a_price_and_no_other() {
        let chosen = Provider::ClaudeKey.models();
        assert!(!chosen.is_empty() && chosen.iter().all(|model| Prices::of(model).is_some()));
        for unknown in ["claude-sonnet-5-5", "claude-sonnet-5-6-20261201", "claude-sonnet", ""] {
            assert!(Prices::of(unknown).is_none(), "{unknown}");
        }
    }

    #[test]
    fn only_a_claude_with_a_price_is_offered() {
        assert_eq!([Prices::name("claude-haiku-5-5-20261001"), Prices::name("claude-opus-5-6")], [Some("claude-haiku-5-5"), Some("claude-opus-5-6")]);
        assert_eq!([Prices::name("claude-opus-5-6-fast"), Prices::name("claude-opus-5"), Prices::name("claude-sonnet-5-5")], [None; 3]);
    }

    #[test]
    fn what_is_held_is_never_less_than_what_is_counted() {
        for (model, prices) in TABLE {
            for question in [1, 2_412, 99_999, 100_000, 100_001, 900_000] {
                let purse = Purse::new(Limits { request: 100 * DOLLAR, day: 100 * DOLLAR }, 0);
                let held = purse.hold(prices.question(question), prices.answer(question), 0, 8_000).expect("enough");
                // as long as it may be or shorter, and read in every way
                for length in [question, question.min(100_000), question / 2] {
                    for (input, write) in [(length, 0), (0, length), (0, 0), (length / 3, length / 3)] {
                        let cost = prices.cost(&usage(input, write, length - input - write, held.answer));
                        assert!(cost <= purse.used(), "{model}, {question}: {cost}");
                    }
                }
                assert_eq!(prices.cost(&usage(0, question, 0, held.answer)), purse.used(), "and no more than it can become");
            }
        }
    }
}
