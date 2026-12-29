# A search with the same key (2026-12-29)

Dates below are dates read. The guides are living pages. No paid request was made.

- **OpenRouter, 2026-12-29.** [Web Search Server Tool](https://openrouter.ai/docs/guides/features/server-tools/web-search),
  [Server Tools](https://openrouter.ai/docs/guides/features/server-tools) and [Responses with annotations](https://openrouter.ai/docs/api_reference/responses/web-search).
  POST to `https://openrouter.ai/api/v1/responses` with the bearer key. Offer only `openrouter:web_search` to a model that can call tools.
  Exa fast costs $0.007 for up to ten results plus the model's tokens. OpenRouter runs it even for a model without native search.
  Set `parameters.max_uses` and top-level `max_tool_calls` to one. Most native engines ignore the former.
  The deprecated [web plugin](https://openrouter.ai/docs/guides/features/plugins/web-search) runs before the model can decline a private question.
  Avoid it and the equivalent `:online` suffix. Count `usage.server_tool_use_details.web_search_requests` once.
  `usage.cost` includes the search. With an upstream key (`is_byok`) it need not cover the model.
- **OpenAI, 2026-12-29.** [Web search](https://developers.openai.com/api/docs/guides/tools-web-search) and
  [Pricing](https://developers.openai.com/api/docs/pricing). POST to `https://api.openai.com/v1/responses` with the bearer key,
  `tools: [{"type":"web_search","search_context_size":"low"}]` and `max_tool_calls: 1`. Look for a completed
  `web_search_call` with action `search`. One call can contain several search terms. $0.010 per call plus model tokens,
  including search content (a fixed 8,000 input tokens for gpt-4o-mini and gpt-4.1-mini). No dollar total.
- **Both.** Read the assistant's `output_text` in `output[].content[]` and its `annotations` of type `url_citation` (title,
  URL and character range). OpenAI requires visible, clickable inline citations when displayed. Freefall carries pages as far as
  the agent's report. The app's answer message still carries only speech. The token fields are `usage.input_tokens` and
  `output_tokens`. Reserving two rounds, 16,000 tokens of results and the rates of `price::UNKNOWN` is a high guess,
  not a provider limit. No second HTTP request after a search might have run.
- **Gemini, 2026-12-29.** [Grounding with Google Search](https://ai.google.dev/gemini-api/docs/google-search?generate-content=true),
  [GenerateContent](https://ai.google.dev/api/generate-content) and [Pricing](https://ai.google.dev/gemini-api/docs/pricing).
  POST to `/v1beta/models/{model}:generateContent` with `x-goog-api-key` and `tools: [{"google_search":{}}]`.
  Read `candidates[].content.parts[].text`, `groundingMetadata.groundingSupports` and `groundingChunks[].web` (title and uri).
  `searchEntryPoint` carries the suggestions to display. `usageMetadata` counts tokens. After allowances, $0.014 per distinct
  nonempty query for Gemini 3 and later, $0.035 per grounded prompt for 2.5. Google says that even queries absent from
  `webSearchQueries` can be billed. No documented single-query limit found.
- **xAI, 2026-12-29.** [Web search](https://docs.grok.com/developers/tools/web-search),
  [Citations](https://docs.grok.com/developers/tools/citations), [Tool usage](https://docs.grok.com/developers/tools/tool-usage-details),
  [Pricing](https://docs.grok.com/developers/pricing) and [Cost tracking](https://docs.grok.com/developers/cost-tracking).
  POST to `https://api.grok.com/v1/responses` with the bearer key and `web_search`. The output has `web_search_call` items
  and text with URL annotations (a label may replace a page title). $0.005 per successful call plus tokens.
  Divide `usage.cost_in_usd_ticks` by ten billion for the whole bill. `max_turns` counts turns, and a turn can run several
  tools. The [Responses reference](https://docs.grok.com/developers/rest-api-reference/inference/responses) shows
  `max_tool_calls` in an example response but gives no promise of a limit on server searches. Leave both uncapped providers off.
