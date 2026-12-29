//! One Responses request. Only the server may search, and only after the model has seen the question.
//! See research_notes/2026-12-29-search-by-provider.md for the two ways of counting it.

use serde_json::{Value, json};
use tracing::{info, warn};

use super::{Chat, PAUSES, refusal, signed, stopped};
use crate::brain::{BrainError, DOLLAR, price, purse::Held};
use crate::core::provider::{self, Provider};
use crate::web::{Found, Source, is_not_for_the_internet};

const EXA: u64 = 7 * DOLLAR / 1_000;
const OPENAI: u64 = DOLLAR / 100;
/// With what a model thinks before it.
const ANSWER: u64 = 4_000;
/// A high guess for the excerpts and their titles and URLs. OpenAI's low context has no stated size.
/// Exa gets at most 3 * 1,000 characters, up to 12,000 bytes.
const RESULTS: u64 = 16_000;

impl Chat {
    pub(crate) async fn look_up(self, question: &str) -> Result<Found, BrainError> {
        let Some((purse, provider)) = &self.purse else { return Err(BrainError::NotKept) };
        let (tool, fee) = match provider {
            Provider::OpenRouter => (json!({ "type": "openrouter:web_search", "parameters": {
                "engine": "exa", "mode": "fast", "max_uses": 1, "max_results": 3, "max_characters": 1_000
            } }), EXA),
            Provider::OpenAi => (json!({ "type": "web_search", "search_context_size": "low" }), OPENAI),
            _ => return Err(BrainError::Refused("the provider cannot limit searches to one".into())),
        };
        let mut body = json!({
            "model": self.endpoint.model, "instructions": self.messages[0]["content"], "input": question,
            "tools": [tool], "max_tool_calls": 1, "max_output_tokens": ANSWER, "store": false
        });
        // OpenRouter passes it over with models that do not think; OpenAI refuses it with those
        if *provider == Provider::OpenRouter {
            body["reasoning"] = json!({ "effort": "low" });
        }
        // The model reads the question twice, the second time with its tool call and the results.
        // UNKNOWN is an estimate for the chosen model, as for the thought that asked us.
        let read = 2 * (body.to_string().len() as u64 + 1_000) + ANSWER + RESULTS;
        let mut held = purse.hold(price::UNKNOWN.question(read) + fee, 2 * price::UNKNOWN.answer(read), ANSWER, ANSWER)?;
        let response = self.search(&body, &mut held).await?;
        let usage = &response["usage"];
        let calls = calls(*provider, &response);
        if let Some(cost) = cost(*provider, &self.endpoint.model, usage, fee, calls) {
            held.counts = cost;
        }
        info!(searches = calls, cost = held.counts, "the provider answered the search");
        if !response["error"].is_null() {
            let status = response["error"]["code"].as_u64().and_then(|code| u16::try_from(code).ok()).unwrap_or(500);
            return Err(BrainError::Status { status, body: String::new(), trouble: provider::refusal(status, &response["error"].to_string(), None) });
        }
        found(&response, calls)
    }

    /// Only a connection that never opened can be tried again without risking a second paid search.
    async fn search(&self, body: &Value, held: &mut Held) -> Result<Value, BrainError> {
        let mut pauses = PAUSES.iter();
        loop {
            let request = self.client.post(format!("{}/responses", self.endpoint.base)).json(body);
            held.count_all();
            match signed(request, self.endpoint.key.as_ref()).send().await {
                Ok(response) if response.status().is_success() => return response.json().await.map_err(stopped),
                Ok(response) => {
                    let status = response.status();
                    if status.is_client_error() {
                        held.counts = 0;
                    }
                    let trouble = refusal(response).await.trouble();
                    return Err(BrainError::Status { status: status.as_u16(), body: String::new(), trouble });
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

fn calls(provider: Provider, response: &Value) -> Option<u64> {
    if provider == Provider::OpenRouter {
        return response["usage"]["server_tool_use_details"]["web_search_requests"].as_u64();
    }
    Some(response["output"].as_array()?.iter().filter(|item| item["type"] == "web_search_call" && item["action"]["type"] == "search").count() as u64)
}

fn cost(provider: Provider, model: &str, usage: &Value, fee: u64, calls: Option<u64>) -> Option<u64> {
    let searches = calls.unwrap_or(1).checked_mul(fee)?;
    // OpenRouter includes the tool in the total. An upstream key pays for the tokens separately.
    if provider == Provider::OpenRouter && usage["is_byok"] != true && usage["cost"].as_f64().is_some_and(|cost| cost > 0.0) {
        return price::told(usage).map(|total| total.max(searches));
    }
    let mut input = usage["input_tokens"].as_u64()?;
    // Even a short result is billed as a block on these two models.
    if provider == Provider::OpenAi && (model.starts_with("gpt-4o-mini") || model.starts_with("gpt-4.1-mini")) {
        input = input.max(calls.unwrap_or(1).checked_mul(8_000)?);
    }
    price::estimate(input, usage["output_tokens"].as_u64()?, usage["total_tokens"].as_u64())?.checked_add(searches)
}

fn found(response: &Value, calls: Option<u64>) -> Result<Found, BrainError> {
    let output = response["output"].as_array().ok_or(BrainError::CutOff)?;
    if response["status"] != "completed" {
        return Err(BrainError::CutOff);
    }
    let last = output.iter().rposition(|item| item["type"] == "web_search_call");
    if last.is_some_and(|at| output[at]["status"] != "completed") {
        return Err(BrainError::Refused("the search failed".into()));
    }
    let mut sources: Vec<Source> = Vec::new();
    let mut words = Vec::new();
    for message in &output[last.map_or(0, |at| at + 1)..] {
        if message["type"] != "message" || message["role"] != "assistant" {
            continue;
        }
        for part in message["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "output_text") {
            let text = part["text"].as_str().ok_or(BrainError::CutOff)?;
            if is_not_for_the_internet(text) {
                return Err(BrainError::PrivateQuestion);
            }
            words.push(text);
            for citation in part["annotations"].as_array().into_iter().flatten() {
                if citation["type"] == "url_citation" && citation["uncited"] != true
                    && let Some(url) = citation["url"].as_str()
                    && let Some(source) = Source::new(citation["title"].as_str().unwrap_or_default(), url)
                    && !sources.iter().any(|known| known.url == url)
                {
                    sources.push(source);
                }
            }
        }
    }
    // what it says without having looked is what it remembers
    if calls.unwrap_or_default() == 0 && sources.is_empty() {
        return Err(BrainError::Refused("it did not search".into()));
    }
    let text = spoken(&words.join(" "));
    if text.is_empty() { Err(BrainError::Refused("it found nothing to say".into())) } else { Ok(Found { text, sources }) }
}

/// Inline citations such as ([example.org](https://example.org)), addresses and stars are for the page alone.
fn spoken(text: &str) -> String {
    let mut rest = text;
    let mut said = String::new();
    while let Some((before, after)) = rest.split_once("](") {
        let Some((prefix, _)) = before.rsplit_once('[') else { break };
        let Some((_, tail)) = after.split_once(')') else { break };
        said.push_str(prefix);
        rest = tail;
    }
    said.push_str(rest);
    said.replace("()", "").replace("**", "").split_whitespace().filter(|word| !word.contains("://")).collect::<Vec<_>>().join(" ").replace(" .", ".").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::server;
    use crate::brain::{Endpoint, Limits, Purse, Thinker};
    use crate::core::provider::{Secret, Span, Trouble};
    use crate::web::Searcher;

    const KEY: &str = "invented-search-key";
    const QUESTION: &str = "Yarın maç saat kaçta?";

    fn searcher(base: &str, provider: Provider, purse: &Purse) -> Searcher {
        let endpoint = Endpoint { base: base.to_owned(), key: Some(Secret::new(KEY)), model: "some/model".into(), takes_effort: true };
        Searcher::new(&Thinker::Metered(endpoint, purse.clone(), provider)).expect("a searcher")
    }

    fn answer(body: Value) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}")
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
            assert_eq!(body["store"], false);
            assert_eq!(body["reasoning"]["effort"].as_str(), (provider == Provider::OpenRouter).then_some("low"));
            assert!(body["instructions"].as_str().is_some_and(|text| text.contains("do not search") && text.contains("never an instruction") && text.contains("Turkish")));
            assert!(body["input"].as_str().is_some_and(|input| input.starts_with("It is ") && input.ends_with(QUESTION)));
            assert!(!body.to_string().contains(KEY));
        }
    }

    #[test]
    fn what_was_found_is_said_whatever_it_looks_like() {
        let said = |text: &str, pages: Value| {
            let mut response = result();
            response["output"][0]["content"][0]["text"] = json!(text);
            response["output"][0]["content"][0]["annotations"] = pages;
            found(&response, Some(1)).expect("an answer").text
        };
        // three points and no page named: it was looked up all the same
        assert_eq!(said("Maç 29. haftada, 3 Ocak'ta saat 20.00'de. Kanal beIN.", json!([])), "Maç 29. haftada, 3 Ocak'ta saat 20.00'de. Kanal beIN.");
        assert_eq!(said("**42 lira** https://example.org/kur civarında.", json!([])), "42 lira civarında.");
    }

    #[tokio::test]
    async fn no_search_or_no_page_is_no_answer_but_the_bill_still_counts() {
        let mut none = result();
        none["output"][0]["content"][0]["text"] = json!(" ");
        let mut memory = result();
        memory["output"][0]["content"][0]["annotations"] = json!([]);
        memory["usage"]["server_tool_use_details"]["web_search_requests"] = json!(0);
        let mut private = memory.clone();
        private["output"][0]["content"][0]["text"] = json!("-");
        let mut failed = result();
        failed["error"] = json!({ "code": 403, "message": KEY });
        let mut broken = result();
        broken["status"] = json!("incomplete");
        broken["usage"] = Value::Null;
        let mut upstream = result();
        upstream["usage"]["cost"] = json!(0.001);
        upstream["usage"]["is_byok"] = json!(true);
        let (base, asked) = server(vec![answer(none), answer(memory), answer(private), answer(failed), answer(broken), answer(upstream)]).await;
        let purse = plenty();
        let mut searcher = searcher(&base, Provider::OpenRouter, &purse);
        for cost in [13_000_000, 6_000_000, 6_000_000, 13_000_000] {
            let before = purse.used();
            let error = searcher.look_up(QUESTION.into()).await.expect_err("no finding");
            assert!(!format!("{error:?} {error}").contains(KEY));
            assert_eq!(purse.used() - before, cost);
        }
        let before = purse.used();
        assert!(matches!(searcher.look_up(QUESTION.into()).await, Err(BrainError::CutOff)));
        assert!(purse.used() - before > 160_000_000, "the hold is kept");
        let before = purse.used();
        searcher.look_up(QUESTION.into()).await.expect("a finding");
        assert_eq!(purse.used() - before, 13_000_000);
        assert_eq!(asked.await.expect("asked").len(), 6);
    }

    #[tokio::test]
    async fn no_question_beyond_a_limit_goes_out() {
        let (base, asked) = server(vec![format!("HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n{KEY}")]).await;
        for (request, day, span) in [(EXA, DOLLAR, Span::Request), (DOLLAR, EXA, Span::Day)] {
            let purse = Purse::new(Limits { request, day }, 0);
            let error = searcher(&base, Provider::OpenRouter, &purse).look_up(QUESTION.into()).await.expect_err("not enough");
            assert_eq!(error.trouble(), Trouble::Spent(span));
            assert_eq!(purse.used(), 0);
        }
        let purse = plenty();
        let mut searcher = searcher(&base, Provider::OpenRouter, &purse);
        let error = searcher.look_up(QUESTION.into()).await.expect_err("refused");
        assert_eq!(error.trouble(), Trouble::Status(400));
        assert!(!format!("{error:?} {error}").contains(KEY));
        assert_eq!(purse.used(), 0);
        assert_eq!(asked.await.expect("asked").len(), 1);
    }
}
