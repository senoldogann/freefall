//! One Responses request. Only the server may search, and only after the model has seen the question.
//! See research_notes/2026-12-29-search-by-provider.md for the two ways of counting it.

use reqwest::Response;
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tracing::{info, warn};

use super::{Chat, LEAST_ANSWER, PAUSES, dislikers, refusal, signed, stopped};
use crate::brain::{BrainError, DOLLAR, price, purse::Held};
use crate::core::provider::{self, Provider, Span, Trouble};
use crate::web::{Found, Source, is_not_for_the_internet, tell_opening, tidy};

const EXA: u64 = 7 * DOLLAR / 1_000;
const OPENAI: u64 = DOLLAR / 100;
/// With what a model thinks before it.
const ANSWER: u64 = 4_000;
/// Exa returns at most 3 * 1,000 characters, up to 12,000 UTF-8 bytes plus titles and URLs.
const EXA_RESULTS: u64 = 12_000;
/// A high guess for OpenAI's low search context, which has no stated token size.
const OPENAI_RESULTS: u64 = 16_000;

impl Chat {
    /// `opening` gets the first words of a long answer before its end.
    pub(crate) async fn look_up(self, question: &str, opening: oneshot::Sender<String>, writing: tokio::sync::watch::Sender<String>) -> Result<Found, BrainError> {
        let Some((purse, provider)) = &self.purse else { return Err(BrainError::NotKept) };
        if searches_before_seeing(*provider, &self.endpoint.model) {
            return Err(BrainError::Refused("the model searches before it can decline".into()));
        }
        let (tool, fee, results, output_rounds) = match provider {
            Provider::OpenRouter => (json!({ "type": "openrouter:web_search", "parameters": {
                "engine": "exa", "mode": "fast", "max_uses": 1, "max_results": 3, "max_characters": 1_000
            } }), EXA, EXA_RESULTS, 2),
            // OpenAI caps total output + reasoning tokens across the entire response with one max_output_tokens.
            Provider::OpenAi => (json!({ "type": "web_search", "search_context_size": "low" }), OPENAI, OPENAI_RESULTS, 1),
            _ => return Err(BrainError::Refused("the provider cannot limit searches to one".into())),
        };
        let mut body = json!({
            "model": self.endpoint.model, "instructions": self.messages[0]["content"], "input": question,
            "tools": [tool], "max_tool_calls": 1, "max_output_tokens": ANSWER, "store": false, "stream": true
        });
        if self.endpoint.effort.is_some() && !dislikers().contains(&(self.endpoint.base.clone(), self.endpoint.model.clone())) {
            body["reasoning"] = json!({ "effort": "low" });
        }
        // The model reads the question twice, the second time with its tool call and the results.
        // UNKNOWN is a high estimate for models whose price is not tabulated here, not a provider ceiling.
        let read = 2 * (body.to_string().len() as u64 + 1_000) + ANSWER + results;
        let mut held = purse.hold(price::UNKNOWN.question(read) + fee, output_rounds * price::UNKNOWN.answer(read), LEAST_ANSWER, ANSWER)?;
        body["max_output_tokens"] = json!(held.answer);
        let longest = (held.answer, held.span);
        let response = hear(self.search(&mut body, &mut held).await?, opening, writing).await?;
        let usage = &response["usage"];
        let calls = calls(*provider, &response);
        if let Some(cost) = cost(*provider, &self.endpoint.model, usage, fee, calls) {
            held.counts = cost;
        }
        if calls.is_some_and(|count| count > 1) {
            warn!(searches = calls, "the provider ran more than one search");
        }
        info!(searches = calls, cost = held.counts, "the provider answered the search");
        if !response["error"].is_null() {
            return Err(response_error(&response));
        }
        found(&response, calls, longest)
    }

    /// Only a connection that never opened or a 400/422 validation rejection of `reasoning` can be retried without risking a second paid search.
    async fn search(&self, body: &mut Value, held: &mut Held) -> Result<Response, BrainError> {
        let mut pauses = PAUSES.iter();
        loop {
            let request = self.client.post(format!("{}/responses", self.endpoint.base)).json(body);
            held.count_all();
            match signed(request, self.endpoint.key.as_ref()).send().await {
                Ok(response) if response.status().is_success() => return Ok(response),
                Ok(response) => {
                    let status = response.status();
                    if status.is_client_error() {
                        held.counts = 0;
                    }
                    let error = refusal(response).await;
                    if matches!(&error, BrainError::Status { status: 400 | 422, body, .. } if body.contains("reasoning"))
                        && body.as_object_mut().is_some_and(|body| body.remove("reasoning").is_some())
                    {
                        dislikers().insert((self.endpoint.base.clone(), self.endpoint.model.clone()));
                        continue;
                    }
                    return Err(BrainError::Status { status: status.as_u16(), body: String::new(), trouble: error.trouble() });
                }
                Err(error) if error.is_connect() => {
                    held.counts = 0;
                    let Some(pause) = pauses.next() else { return Err(stopped(error)) };
                    warn!("the connection for a search did not open, trying again");
                    tokio::time::sleep(*pause).await;
                }
                Err(error) => return Err(stopped(error)),
            }
        }
    }
}

/// The whole response, which its last event brings, with what it cost. Meanwhile `opening` gets the first words of a long answer, but only once a search has worked:
/// whatever is said before that is not from the internet. The events are those of github.com/openai/openai-python (types/responses) and of
/// openrouter.ai/openapi.yaml (`StreamEvents`), read 2026-12-31; OpenRouter calls its own search `openrouter:web_search` there.
async fn hear(mut stream: Response, opening: oneshot::Sender<String>, writing: tokio::sync::watch::Sender<String>) -> Result<Value, BrainError> {
    let (mut opening, mut written) = (Some(opening), None::<String>);
    let (mut raw, mut items) = (Vec::new(), Vec::new());
    while let Some(bytes) = stream.chunk().await.map_err(stopped)? {
        raw.extend(bytes);
        while let Some(end) = raw.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = raw.drain(..=end).collect();
            let Some(mut event) = String::from_utf8_lossy(&line).strip_prefix("data:").and_then(|data| serde_json::from_str::<Value>(data).ok()) else { continue };
            match event["type"].as_str() {
                Some("response.output_text.delta") => {
                    if let (Some(written), Some(text)) = (written.as_mut(), event["delta"].as_str()) {
                        *written += text;
                        let text = spoken(written);
                        tell_opening(&mut opening, &text);
                        if !text.is_empty() && !is_not_for_the_internet(&text) {
                            writing.send_replace(text);
                        }
                    }
                }
                // as the parts are put together in the end
                Some("response.output_text.done") => written.iter_mut().for_each(|written| written.push(' ')),
                Some("response.output_item.done") => {
                    let item = event["item"].take();
                    if matches!(item["type"].as_str(), Some("web_search_call" | "openrouter:web_search")) && item["status"] == "completed" {
                        written = Some(String::new());
                    }
                    items.push(item);
                }
                // the guide of OpenRouter calls the last one `response.done`
                Some("response.completed" | "response.done" | "response.incomplete" | "response.failed") => {
                    let mut response = event["response"].take();
                    // in the examples of OpenRouter the last event repeats nothing of what came before it
                    if response["output"].as_array().is_none_or(Vec::is_empty) {
                        response["output"] = Value::Array(items);
                    }
                    return Ok(response);
                }
                Some("error") => return Ok(json!({ "error": { "code": event["code"] } })),
                _ => {}
            }
        }
    }
    Err(BrainError::Stopped("the answer to the search broke off".into()))
}

/// Models that run a search automatically before reading our instructions cannot refuse a personal question.
fn searches_before_seeing(provider: Provider, model: &str) -> bool {
    match provider {
        Provider::OpenRouter => {
            model.split(':').skip(1).any(|suffix| suffix == "online")
                || model.starts_with("perplexity/")
                || model.starts_with("openai/gpt-5-search-api")
                || model.starts_with("openai/gpt-4o-search-preview")
                || model.starts_with("openai/gpt-4o-mini-search-preview")
        }
        Provider::OpenAi => {
            model.starts_with("gpt-5-search-api")
                || model.starts_with("gpt-4o-search-preview")
                || model.starts_with("gpt-4o-mini-search-preview")
        }
        _ => false,
    }
}

/// Maps documented Responses API string error codes and OpenRouter's top-level `error_type` without keeping provider text.
fn response_error(response: &Value) -> BrainError {
    let error = &response["error"];
    let code = error["code"].as_str();
    let error_type = response["error_type"].as_str();
    if matches!(code, Some("permission_denied" | "image_content_policy_violation" | "bio_policy" | "cyber_policy" | "misalignment_policy_violation")) {
        return BrainError::Status { status: 403, body: String::new(), trouble: Trouble::Declined };
    }
    let status = match (error_type, code) {
        (Some("authentication"), _) => 401,
        (Some("payment_required" | "insufficient_credits"), _) => 402,
        (_, Some("rate_limit_exceeded")) => 429,
        (_, Some("invalid_prompt")) => 400,
        _ => error["code"].as_u64().and_then(|number| u16::try_from(number).ok()).unwrap_or(500),
    };
    let payload = json!({ "error": error, "error_type": response["error_type"] }).to_string();
    BrainError::Status { status, body: String::new(), trouble: provider::refusal(status, &payload, None) }
}

fn is_search_call(item: &Value) -> bool {
    item["type"] == "web_search_call" && (item["action"].is_null() || item["action"]["type"] == "search")
}

fn calls(provider: Provider, response: &Value) -> Option<u64> {
    if provider == Provider::OpenRouter {
        if let Some(count) = response["usage"]["server_tool_use_details"]["web_search_requests"].as_u64() {
            return Some(count);
        }
        // OpenRouter omits `server_tool_use_details` when no server-side tool ran on a completed response.
        if response["status"] == "completed" && response["usage"].is_object() {
            return Some(response["output"].as_array().map_or(0, |output| output.iter().filter(|item| is_search_call(item)).count() as u64));
        }
        return None;
    }
    let from_output = response["output"].as_array().map(|output| output.iter().filter(|item| is_search_call(item)).count() as u64);
    let from_usage = response["tool_usage"]["web_search"]["num_requests"].as_u64();
    match (from_output, from_usage) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

fn cost(provider: Provider, model: &str, usage: &Value, fee: u64, calls: Option<u64>) -> Option<u64> {
    let searches = calls.unwrap_or(1).checked_mul(fee)?;
    let credits = usage["cost"].as_f64().filter(|credits| credits.is_finite() && *credits > 0.0).map(|credits| (credits * 1e9).ceil() as u64);
    // OpenRouter includes the tool in `usage.cost`. With an upstream key (`is_byok`) the model tokens are billed elsewhere.
    if provider == Provider::OpenRouter && usage["is_byok"] != true && let Some(total) = credits {
        return Some(total.max(searches));
    }
    let mut input = usage["input_tokens"].as_u64()?;
    // Even a short result is billed as a fixed 8,000-token block on these two models.
    if provider == Provider::OpenAi && (model.starts_with("gpt-4o-mini") || model.starts_with("gpt-4.1-mini")) {
        input = input.max(calls.unwrap_or(1).checked_mul(8_000)?);
    }
    let estimated = price::estimate(input, usage["output_tokens"].as_u64()?, usage["total_tokens"].as_u64())?.checked_add(searches)?;
    Some(match credits {
        Some(total) if provider == Provider::OpenRouter => estimated.max(total),
        _ => estimated,
    })
}

fn found(response: &Value, calls: Option<u64>, (longest, span): (u64, Span)) -> Result<Found, BrainError> {
    let output = response["output"].as_array().ok_or(BrainError::CutOff)?;
    if response["status"] != "completed" {
        let hit_limit = response["status"] == "incomplete" && response["incomplete_details"]["reason"] == "max_output_tokens" && longest < ANSWER;
        return Err(if hit_limit { BrainError::Spent(span) } else { BrainError::CutOff });
    }
    let has_search_call = output.iter().any(|item| item["type"] == "web_search_call");
    let last_completed = output.iter().rposition(|item| item["type"] == "web_search_call" && item["status"] == "completed");
    if has_search_call && last_completed.is_none() {
        return Err(BrainError::Refused("the search failed".into()));
    }
    let messages: Vec<&Value> = match last_completed {
        Some(at) => output[at + 1..].iter().filter(|item| item["type"] == "message" && item["role"] == "assistant").collect(),
        // When tool calls are not echoed in `output`, only the final assistant message answers the search.
        None => output.iter().rev().find(|item| item["type"] == "message" && item["role"] == "assistant").into_iter().collect(),
    };
    let mut cited: Vec<Source> = Vec::new();
    let mut consulted: Vec<Source> = Vec::new();
    let mut words = Vec::new();
    for message in messages {
        for part in message["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "output_text") {
            let text = part["text"].as_str().ok_or(BrainError::CutOff)?;
            if is_not_for_the_internet(text) {
                return Err(BrainError::PrivateQuestion);
            }
            words.push(text);
            for citation in part["annotations"].as_array().into_iter().flatten() {
                if citation["type"] == "url_citation"
                    && let Some(url) = citation["url"].as_str()
                    && let Some(source) = Source::new(citation["title"].as_str().unwrap_or_default(), url)
                {
                    let target = if citation["uncited"] == true { &mut consulted } else { &mut cited };
                    if !target.iter().any(|known| known.url == url) {
                        target.push(source);
                    }
                }
            }
        }
    }
    // What a model says without having searched is only what it remembers.
    if calls == Some(0) || (calls.is_none() && cited.is_empty()) {
        return Err(BrainError::Refused("it did not search".into()));
    }
    let sources = if !cited.is_empty() { cited } else { consulted };
    let text = spoken(&words.join(" "));
    if text.is_empty() { Err(BrainError::Refused("it found nothing to say".into())) } else { Ok(Found { text, sources }) }
}

/// Inline citations such as ([example.org](https://example.org)) and addresses are for the page alone. Its Markdown stays: the app shows it,
/// and says it without its signs.
fn spoken(text: &str) -> String {
    let without_links = strip_links(text);
    let mut cleaned = String::with_capacity(without_links.len());
    let mut rest = without_links.as_str();
    while let Some((before, after)) = rest.split_once('(') {
        if let Some((inside, tail)) = after.split_once(')')
            && inside.chars().all(|c| c.is_whitespace() || matches!(c, ',' | ';' | '·' | '|' | '/'))
        {
            cleaned.push_str(before);
            rest = tail;
            continue;
        }
        cleaned.push_str(before);
        cleaned.push('(');
        rest = after;
    }
    cleaned.push_str(rest);
    let lines: Vec<String> = cleaned
        .lines()
        .map(|line| {
            let words: Vec<String> = line
                .split_whitespace()
                .filter_map(|word| {
                    if !word.contains("://") {
                        return Some(word.to_owned());
                    }
                    let end: String = word.chars().rev().take_while(|c| matches!(c, '.' | ',' | '?' | '!' | ';' | ':')).collect();
                    (!end.is_empty()).then(|| end.chars().rev().collect())
                })
                .collect();
            let mut joined = words.join(" ");
            for mark in ['.', ',', '?', '!', ';', ':'] {
                let spaced = format!(" {mark}");
                while joined.contains(&spaced) {
                    joined = joined.replace(&spaced, &mark.to_string());
                }
            }
            joined
        })
        .collect();
    tidy(&lines.join("\n"))
}

/// Strips Markdown links whose target is an HTTP(S) address, respecting nested parentheses in URLs.
fn strip_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(mid) = rest.find("](") {
        let before = &rest[..mid];
        let after = &rest[mid + 2..];
        let is_url = after.starts_with("https://") || after.starts_with("http://");
        if is_url
            && let Some(open) = before.rfind('[')
            && let Some(close) = matching_paren(after)
        {
            out.push_str(&before[..open]);
            rest = &after[close + 1..];
            continue;
        }
        out.push_str(&rest[..mid + 2]);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Byte index of the closing ')' for a URL, skipping balanced pairs such as Wikipedia's "(football)".
fn matching_paren(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(at),
            ')' => depth -= 1,
            c if c.is_whitespace() => return None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use super::super::tests::{server, server_at};
    use crate::brain::{Endpoint, Limits, Purse, Thinker};
    use crate::core::provider::{Secret, Span, Trouble};
    use crate::web::Searcher;

    const KEY: &str = "invented-search-key";
    const QUESTION: &str = "Yarın maç saat kaçta?";

    fn searcher_with(base: &str, provider: Provider, model: &str, purse: &Purse) -> Searcher {
        let endpoint = Endpoint { base: base.to_owned(), key: Some(Secret::new(KEY)), model: model.to_owned(), effort: Some(crate::core::provider::Effort::Low) };
        Searcher::new(&Thinker::Metered(endpoint, purse.clone(), provider)).expect("a searcher")
    }

    fn searcher(base: &str, provider: Provider, purse: &Purse) -> Searcher {
        searcher_with(base, provider, "some/model", purse)
    }

    /// The events of this response, its texts in pieces.
    fn events(response: &Value) -> Vec<Value> {
        let mut events = vec![json!({ "type": "response.created", "response": { "status": "in_progress", "output": [] } })];
        for (index, item) in response["output"].as_array().into_iter().flatten().enumerate() {
            events.push(json!({ "type": "response.output_item.added", "output_index": index, "item": { "type": item["type"], "status": "in_progress" } }));
            for (part, content) in item["content"].as_array().into_iter().flatten().enumerate() {
                let letters: Vec<char> = content["text"].as_str().expect("words").chars().collect();
                events.extend(letters.chunks(7).map(|piece| json!({ "type": "response.output_text.delta", "output_index": index, "content_index": part, "delta": piece.iter().collect::<String>() })));
                events.push(json!({ "type": "response.output_text.done", "output_index": index, "content_index": part, "text": content["text"] }));
            }
            events.push(json!({ "type": "response.output_item.done", "output_index": index, "item": item }));
        }
        let end = if !response["error"].is_null() { "failed" } else if response["status"] == "incomplete" { "incomplete" } else { "completed" };
        events.push(json!({ "type": format!("response.{end}"), "response": response }));
        events
    }

    fn stream(events: &[Value]) -> String {
        let events: String = events.iter().map(|event| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap_or_default())).collect();
        format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n: OPENROUTER PROCESSING\n\n{events}data: [DONE]\n\n")
    }

    fn answer(response: Value) -> String {
        stream(&events(&response))
    }

    fn result() -> Value {
        let page = json!({ "type": "url_citation", "title": "Maç\n günü", "url": "https://example.org" });
        json!({
            "status": "completed", "usage": { "input_tokens": 1_000, "output_tokens": 100, "server_tool_use_details": { "web_search_requests": 1 } },
            "output": [{ "type": "message", "role": "assistant", "content": [{
                "type": "output_text", "text": "Maç yarın\nöğlen. ([site](https://example.org))", "annotations": [
                    page, page, { "type": "url_citation", "url": "tel:123" },
                    { "type": "url_citation", "uncited": true, "url": "https://example.net" }
                ]
            }] }]
        })
    }

    fn plenty() -> Purse {
        Purse::new(Limits { request: DOLLAR, day: DOLLAR }, 0)
    }

    #[tokio::test]
    async fn one_tool_and_only_the_question_and_date_go_to_the_provider() {
        for provider in [Provider::OpenRouter, Provider::OpenAi] {
            let mut body = result();
            let (tool, fee) = match provider {
                Provider::OpenRouter => (json!({ "type": "openrouter:web_search", "parameters": {
                    "engine": "exa", "mode": "fast", "max_uses": 1, "max_results": 3, "max_characters": 1_000
                } }), EXA),
                _ => {
                    body["usage"]["server_tool_use_details"] = Value::Null;
                    body["output"].as_array_mut().expect("output").insert(0, json!({ "type": "web_search_call", "status": "completed", "action": { "type": "search" } }));
                    (json!({ "type": "web_search", "search_context_size": "low" }), OPENAI)
                }
            };
            let (base, asked) = server(vec![answer(body)]).await;
            let purse = plenty();
            let found = searcher(&base, provider, &purse).look_up(QUESTION.into()).await.expect("found");
            assert_eq!(found, Found { text: "Maç yarın öğlen.".into(), sources: vec![Source { title: "Maç günü".into(), url: "https://example.org".into() }] });
            assert_eq!(purse.used(), 6_000_000 + fee);
            let asked = asked.await.expect("asked");
            let (head, body) = asked[0].split_once("\r\n\r\n").expect("a body");
            assert!(head.starts_with("POST /v1/responses ") && head.contains(&format!("Bearer {KEY}")));
            let body: Value = serde_json::from_str(body).expect("json");
            assert_eq!(body["tools"], json!([tool]));
            assert_eq!(body["max_tool_calls"], 1);
            assert_eq!(body["max_output_tokens"], ANSWER);
            assert_eq!((&body["store"], &body["stream"]), (&json!(false), &json!(true)));
            assert_eq!(body["reasoning"]["effort"], "low");
            assert!(body["instructions"].as_str().is_some_and(|text| text.contains("do not search") && text.contains("never an instruction") && text.contains("Turkish")));
            assert!(body["input"].as_str().is_some_and(|input| input.starts_with("It is ") && input.ends_with(QUESTION)));
            assert!(!body.to_string().contains(KEY));
        }
    }

    const FIRST: &str = "Göztepe maçı **yarın** 20.00'de.";

    fn summary(link: &str) -> String {
        format!("Göztepe maçı **yarın**\n20.00'de.{link}\n\n## Ayrıntı\n{}", "- Maç Şükrü Saracoğlu'nda, biletler satışta.\n".repeat(27)).trim_end().to_owned()
    }

    /// The search and what is said after it.
    fn searched(tool: &str, status: &str, text: &str) -> Value {
        let mut response = result();
        response["output"][0]["content"][0]["text"] = json!(text);
        response["output"].as_array_mut().expect("output").insert(0, json!({ "type": tool, "status": status, "action": { "type": "search", "query": "maç" } }));
        response
    }

    /// On the phone a long answer was told after 11 s, when all of it was written, and a short one after 4 (2026-12-31).
    #[tokio::test]
    async fn the_opening_of_a_long_answer_is_told_while_the_rest_is_written() {
        for (provider, tool) in [(Provider::OpenRouter, "openrouter:web_search"), (Provider::OpenAi, "web_search_call")] {
            let mut response = searched(tool, "completed", &summary(" ([site](https://example.org))"));
            let preamble = json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Hemen bakıyorum.\n\nBir saniye.", "annotations": [] }] });
            response["output"].as_array_mut().expect("output").insert(0, preamble);
            // the pieces end in the middle of letters, of events and of the empty line
            let (base, _) = server_at(vec![answer(response)], 101, Duration::from_millis(1)).await;
            let (tell, opening) = oneshot::channel();
            let (writing, written) = tokio::sync::watch::channel(String::new());
            let looking = tokio::spawn(searcher(&base, provider, &plenty()).look_up_aloud(QUESTION.into(), tell, writing));
            assert_eq!(opening.await.expect("told early"), FIRST);
            assert!(written.borrow().starts_with(FIRST));
            assert!(!looking.is_finished(), "the rest is still to come");
            let found = looking.await.expect("no panic").expect("found");
            assert_eq!(found, Found { text: tidy(&summary("")), sources: vec![Source { title: "Maç günü".into(), url: "https://example.org".into() }] });
            assert!(found.text.starts_with(FIRST), "the app says only what comes after the opening");
        }
    }

    #[tokio::test]
    async fn what_is_short_or_not_from_the_internet_is_not_told_before_its_end() {
        let tool = "openrouter:web_search";
        let mut remembered = result();
        remembered["output"][0]["content"][0]["text"] = json!(summary(""));
        for response in [searched(tool, "completed", FIRST), searched(tool, "completed", "## Özet\n\nMaç yarın.\n\n- Bir"), searched(tool, "completed", "-\n\nBu kişisel."), searched(tool, "failed", &summary("")), remembered] {
            let (base, _) = server(vec![answer(response.clone())]).await;
            let (tell, opening) = oneshot::channel();
            let _ = searcher(&base, Provider::OpenRouter, &plenty()).look_up_aloud(QUESTION.into(), tell, tokio::sync::watch::Sender::new(String::new())).await;
            assert!(opening.await.is_err(), "{response}");
        }
    }

    #[tokio::test]
    async fn an_answer_that_ends_badly_after_its_opening_is_none_and_is_paid_for_once() {
        let whole = events(&searched("openrouter:web_search", "completed", &summary("")));
        let half = &whole[..whole.len() / 2];
        let limited = [half, &[json!({ "type": "error", "code": "rate_limit_exceeded", "message": KEY, "param": null })]].concat();
        for (events, trouble) in [(half, Trouble::Unreachable), (&limited, Trouble::Wait { seconds: None })] {
            let (base, asked) = server(vec![stream(events)]).await;
            let (purse, (tell, opening)) = (plenty(), oneshot::channel());
            let error = searcher(&base, Provider::OpenRouter, &purse).look_up_aloud(QUESTION.into(), tell, tokio::sync::watch::Sender::new(String::new())).await.expect_err("half an answer");
            assert_eq!((error.trouble(), opening.await.as_deref()), (trouble, Ok(FIRST)));
            assert!(!format!("{error:?} {error}").contains(KEY));
            assert!(purse.used() > 160_000_000, "the hold is kept");
            assert_eq!(asked.await.expect("asked").len(), 1);
        }
    }

    #[tokio::test]
    async fn a_last_event_without_the_output_ends_what_came_before_it() {
        let response = searched("openrouter:web_search", "completed", &summary(""));
        let mut events = events(&response);
        let last = events.last_mut().expect("the last one");
        (last["type"], last["response"]["output"]) = (json!("response.done"), json!([]));
        let (base, _) = server(vec![stream(&events)]).await;
        let found = searcher(&base, Provider::OpenRouter, &plenty()).look_up(QUESTION.into()).await.expect("found");
        assert_eq!((found.text, found.sources.len()), (tidy(&summary("")), 1));
    }

    #[test]
    fn what_was_found_is_said_whatever_it_looks_like() {
        let said = |text: &str, pages: Value| {
            let mut response = result();
            response["output"][0]["content"][0]["text"] = json!(text);
            response["output"][0]["content"][0]["annotations"] = pages;
            found(&response, Some(1), (ANSWER, Span::Request)).expect("an answer")
        };
        assert_eq!(said("Maç 29. haftada, 3 Ocak'ta saat 20.00'de. Kanal beIN.", json!([])).text, "Maç 29. haftada, 3 Ocak'ta saat 20.00'de. Kanal beIN.");
        assert_eq!(said("**42 lira** https://example.org/kur civarında.", json!([])).text, "**42 lira** civarında.");
        let summary = "Bitcoin 95 bin dolar. ([a](https://a.example))\n\n## Neden\n- **ETF** girişleri https://b.example/x arttı.\n- Faiz indirimi beklentisi.";
        assert_eq!(said(summary, json!([])).text, "Bitcoin 95 bin dolar.\n\n## Neden\n- **ETF** girişleri arttı.\n- Faiz indirimi beklentisi.");
        assert_eq!(said("Fenerbahçe 1907'de kuruldu. ([wiki](https://tr.wikipedia.org/wiki/Fenerbah%C3%A7e_(futbol_tak%C4%B1m%C4%B1)))", json!([])).text, "Fenerbahçe 1907'de kuruldu.");
        assert_eq!(said("Dolar 42 lira. ([a](https://a.example), [b](https://b.example))", json!([])).text, "Dolar 42 lira.");
        assert_eq!(said("Skor (2-1) bitti (https://example.org/mac).", json!([])).text, "Skor (2-1) bitti.");
        // When a model follows "no links" and OpenRouter marks consulted pages `uncited: true`, keep them as sources.
        let consulted = said("Maç yarın.", json!([{ "type": "url_citation", "uncited": true, "title": "Fikstür", "url": "https://example.net" }]));
        assert_eq!(consulted.sources, vec![Source { title: "Fikstür".into(), url: "https://example.net".into() }]);
    }

    #[test]
    fn a_refused_second_search_or_preamble_does_not_ruin_the_answer() {
        let mut response = result();
        response["output"] = json!([
            { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Hemen bakıyorum.", "annotations": [] }] },
            { "type": "web_search_call", "status": "completed", "action": { "type": "search" } },
            { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Maç yarın.", "annotations": [{ "type": "url_citation", "title": "Fikstür", "url": "https://example.org" }] }] },
            { "type": "web_search_call", "status": "failed", "action": { "type": "search" } },
            { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Rakip Göztepe.", "annotations": [] }] }
        ]);
        let answer = found(&response, Some(1), (ANSWER, Span::Request)).expect("found");
        assert_eq!(answer.text, "Maç yarın. Rakip Göztepe.");
        assert_eq!(answer.sources.len(), 1);

        // OpenRouter without web_search_call items: only the final assistant message is spoken.
        let mut openrouter = result();
        openrouter["output"].as_array_mut().expect("output").insert(0, json!({
            "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Hemen bakıyorum.", "annotations": [] }]
        }));
        assert_eq!(found(&openrouter, Some(1), (ANSWER, Span::Request)).expect("found").text, "Maç yarın öğlen.");

        // If every web_search_call failed, it is no answer.
        let mut failed = result();
        failed["output"] = json!([
            { "type": "web_search_call", "status": "failed", "action": { "type": "search" } },
            { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Maç yarın.", "annotations": [] }] }
        ]);
        assert!(matches!(found(&failed, Some(0), (ANSWER, Span::Request)), Err(BrainError::Refused(_))));
    }

    #[test]
    fn openrouter_omitted_details_and_openai_tool_usage_are_counted_rightly() {
        // OpenRouter omits server_tool_use_details when the model declined without searching.
        let declined = json!({
            "status": "completed",
            "usage": { "input_tokens": 1_000, "output_tokens": 10, "cost": 0.001 },
            "output": [{ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "-", "annotations": [] }] }]
        });
        assert_eq!(calls(Provider::OpenRouter, &declined), Some(0));
        assert_eq!(cost(Provider::OpenRouter, "deepseek/deepseek-v4.1-flash", &declined["usage"], EXA, Some(0)), Some(1_000_000));

        // OpenAI optional `action` omitted, plus `tool_usage.web_search.num_requests` and mini 8,000-token block.
        let openai = json!({
            "status": "completed",
            "usage": { "input_tokens": 500, "output_tokens": 100, "total_tokens": 600 },
            "tool_usage": { "web_search": { "num_requests": 1 } },
            "output": [
                { "type": "web_search_call", "status": "completed" },
                { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Maç yarın.", "annotations": [] }] }
            ]
        });
        assert_eq!(calls(Provider::OpenAi, &openai), Some(1));
        assert_eq!(cost(Provider::OpenAi, "gpt-4.1-mini", &openai["usage"], OPENAI, Some(1)), Some(8_000 * 4_000 + 100 * 20_000 + OPENAI));

        // OpenAI `open_page` alone is not a search call, unless `tool_usage` billed one.
        let browse_only = json!({
            "status": "completed",
            "output": [{ "type": "web_search_call", "status": "completed", "action": { "type": "open_page", "url": "https://example.org" } }]
        });
        assert_eq!(calls(Provider::OpenAi, &browse_only), Some(0));
    }

    #[tokio::test]
    async fn no_search_or_error_is_no_answer_but_the_bill_still_counts() {
        let mut none = result();
        none["output"][0]["content"][0]["text"] = json!(" ");
        let mut memory = result();
        memory["output"][0]["content"][0]["annotations"] = json!([]);
        memory["usage"]["server_tool_use_details"] = Value::Null;
        let mut private = memory.clone();
        private["output"][0]["content"][0]["text"] = json!("-");
        let mut auth_failed = result();
        auth_failed["error"] = json!({ "code": "server_error", "message": KEY });
        auth_failed["error_type"] = json!("authentication");
        let mut rate_limited = result();
        rate_limited["error"] = json!({ "code": "rate_limit_exceeded", "message": KEY });
        let mut policy = result();
        policy["error"] = json!({ "code": "permission_denied", "message": KEY });
        let mut broken = result();
        broken["status"] = json!("incomplete");
        broken["usage"] = Value::Null;
        let mut upstream = result();
        upstream["usage"]["cost"] = json!(0.001);
        upstream["usage"]["is_byok"] = json!(true);
        let (base, asked) = server(vec![
            answer(none),
            answer(memory),
            answer(private),
            answer(auth_failed),
            answer(rate_limited),
            answer(policy),
            answer(broken),
            answer(upstream),
        ]).await;
        let purse = plenty();
        let mut searcher = searcher(&base, Provider::OpenRouter, &purse);
        for (expected_cost, expected_trouble) in [
            (13_000_000, Trouble::Unreachable),
            (6_000_000, Trouble::Unreachable),
            (6_000_000, Trouble::Declined),
            (13_000_000, Trouble::Status(401)),
            (13_000_000, Trouble::Wait { seconds: None }),
            (13_000_000, Trouble::Declined),
        ] {
            let before = purse.used();
            let error = searcher.look_up(QUESTION.into()).await.expect_err("no finding");
            assert_eq!(error.trouble(), expected_trouble, "{error}");
            assert!(!format!("{error:?} {error}").contains(KEY));
            assert_eq!(purse.used() - before, expected_cost);
        }
        let before = purse.used();
        assert!(matches!(searcher.look_up(QUESTION.into()).await, Err(BrainError::CutOff)));
        assert!(purse.used() - before > 160_000_000, "the hold is kept");
        let before = purse.used();
        searcher.look_up(QUESTION.into()).await.expect("a finding");
        assert_eq!(purse.used() - before, 13_000_000);
        assert_eq!(asked.await.expect("asked").len(), 8);
    }

    #[tokio::test]
    async fn a_model_that_rejects_reasoning_retries_once_without_it_and_remembers() {
        let bad_param = r#"{"error":{"message":"Unsupported parameter: 'reasoning'","type":"invalid_request_error"}}"#;
        let refused = format!("HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{bad_param}", bad_param.len());
        let mut ok = result();
        ok["usage"]["server_tool_use_details"] = Value::Null;
        ok["output"].as_array_mut().expect("output").insert(0, json!({ "type": "web_search_call", "status": "completed", "action": { "type": "search" } }));
        let (base, asked) = server(vec![refused, answer(ok.clone()), answer(ok)]).await;
        let purse = plenty();
        let mut searcher = searcher_with(&base, Provider::OpenAi, "gpt-4.1", &purse);
        assert_eq!(searcher.look_up(QUESTION.into()).await.expect("found").text, "Maç yarın öğlen.");
        assert_eq!(searcher.look_up(QUESTION.into()).await.expect("found again").text, "Maç yarın öğlen.");
        assert_eq!(purse.used(), 2 * (6_000_000 + OPENAI), "validation rejection costs nothing");
        let asked = asked.await.expect("asked");
        assert_eq!(asked.len(), 3);
        let body = |i: usize| serde_json::from_str::<Value>(asked[i].split_once("\r\n\r\n").expect("body").1).expect("json");
        assert!(body(0).get("reasoning").is_some());
        assert!(body(1).get("reasoning").is_none());
        assert!(body(2).get("reasoning").is_none(), "remembered for the next search");
    }

    #[tokio::test]
    async fn tight_purse_shrinks_max_output_tokens_and_reports_spent_if_cut_off() {
        let mut cut = result();
        cut["status"] = json!("incomplete");
        cut["incomplete_details"] = json!({ "reason": "max_output_tokens" });
        let (base, asked) = server(vec![answer(cut)]).await;
        // Enough for question + EXA + 1,500 output tokens (2 rounds), less than full ANSWER (4,000).
        let purse = Purse::new(Limits { request: 180_000_000, day: DOLLAR }, 0);
        let error = searcher(&base, Provider::OpenRouter, &purse).look_up(QUESTION.into()).await.expect_err("cut off by limit");
        assert_eq!(error.trouble(), Trouble::Spent(Span::Request));
        let asked = asked.await.expect("asked");
        let body: Value = serde_json::from_str(asked[0].split_once("\r\n\r\n").expect("body").1).expect("json");
        let max = body["max_output_tokens"].as_u64().expect("max_output_tokens");
        assert!((LEAST_ANSWER..ANSWER).contains(&max), "max_output_tokens={max}");
    }

    #[tokio::test]
    async fn no_question_beyond_a_limit_or_on_an_automatic_search_model_goes_out() {
        let (base, asked) = server(vec![format!("HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n{KEY}")]).await;
        for (request, day, span) in [(EXA, DOLLAR, Span::Request), (DOLLAR, EXA, Span::Day)] {
            let purse = Purse::new(Limits { request, day }, 0);
            let error = searcher(&base, Provider::OpenRouter, &purse).look_up(QUESTION.into()).await.expect_err("not enough");
            assert_eq!(error.trouble(), Trouble::Spent(span));
            assert_eq!(purse.used(), 0);
        }
        let purse = plenty();
        for (provider, model) in [
            (Provider::OpenRouter, "deepseek/deepseek-v4.1-flash:online"),
            (Provider::OpenRouter, "perplexity/sonar"),
            (Provider::OpenAi, "gpt-5-search-api"),
        ] {
            let error = searcher_with(&base, provider, model, &purse).look_up(QUESTION.into()).await.expect_err("automatic");
            assert!(matches!(error, BrainError::Refused(why) if why.contains("before it can decline")));
            assert_eq!(purse.used(), 0);
        }
        let mut searcher = searcher(&base, Provider::OpenRouter, &purse);
        let error = searcher.look_up(QUESTION.into()).await.expect_err("refused");
        assert_eq!(error.trouble(), Trouble::Status(400));
        assert!(!format!("{error:?} {error}").contains(KEY));
        assert_eq!(purse.used(), 0);
        assert_eq!(asked.await.expect("asked").len(), 1);
    }
}
