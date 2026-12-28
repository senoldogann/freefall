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

impl Prices {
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
