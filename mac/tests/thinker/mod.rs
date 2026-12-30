//! Who the exams ask, chosen by `MODEL`, `BASE`, `API_KEY` and `EFFORT` (tests/hard.rs says how).

use freefall::brain::{Endpoint, Thinker};
use freefall::core::provider::{Effort, SONNET, Secret};

pub fn thinker() -> Thinker {
    thinker_from(|name| std::env::var(name).ok()).unwrap_or_else(|why| panic!("{why}"))
}

pub fn thinker_from(get: impl Fn(&str) -> Option<String>) -> Result<Thinker, String> {
    let var = |name| get(name).map(|value| value.trim().to_owned()).filter(|value| !value.is_empty());
    let Some(base) = var("BASE") else {
        return Ok(Thinker::plan(&var("MODEL").unwrap_or_else(|| SONNET.to_owned())));
    };
    let model = var("MODEL").ok_or("BASE requires MODEL")?;
    let key = var("API_KEY").map(|key| Secret::new(&key));
    let effort = match var("EFFORT").as_deref() {
        None => Some(Effort::Low),
        Some("0") => None,
        Some(value) => Some(serde_json::from_value(serde_json::Value::String(value.into())).map_err(|why| format!("invalid EFFORT: {why}"))?),
    };
    Ok(Thinker::Other(Endpoint { base: base.trim_end_matches('/').to_owned(), key, model, effort }))
}
