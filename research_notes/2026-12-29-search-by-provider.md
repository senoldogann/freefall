# A search with the same key (2026-12-29)

Dates below are dates read. The guides are living pages. No paid request was made.

- **OpenRouter, 2026-12-29.** [Web Search Server Tool](https://openrouter.ai/docs/guides/features/server-tools/web-search),
  [Server Tools](https://openrouter.ai/docs/guides/features/server-tools), [Responses Overview](https://openrouter.ai/docs/api_reference/responses/overview),
  [Responses with annotations](https://openrouter.ai/docs/api_reference/responses/web-search),
  [Responses Error Handling](https://openrouter.ai/docs/api_reference/responses/error-handling),
  [Usage Accounting](https://openrouter.ai/docs/cookbook/administration/usage-accounting) and OpenAPI (`/openapi.yaml`).
  POST to `https://openrouter.ai/api/v1/responses` with the bearer key and `store: false` (`store: true` returns 400).
  Offer only `openrouter:web_search` to a model that can call tools.
  Exa `fast` costs $0.007 for up to ten results plus the model's tokens. OpenRouter runs it even for a model without native search.
  In `GET /api/v1/models`, `deepseek/deepseek-v4.1-flash` supports `tools` and `reasoning` (`default_effort: "high"`, `supported_efforts: ["max", "high", "low", "none"]`),
  so passing `reasoning: { effort: "low" }` avoids high-effort reasoning on a lookup.
  Set `parameters.max_uses` and top-level `max_tool_calls` to one. Most native engines ignore the former (forwarded only to Anthropic).
  The deprecated [web plugin](https://openrouter.ai/docs/guides/features/plugins/web-search), the `:online` suffix and Perplexity Sonar models search before the model can decline a private question; refuse them.
  Count `usage.server_tool_use_details.web_search_requests` once; `server_tool_use_details` is omitted when no server-side tool ran.
  `usage.cost` includes the search. With an upstream key (`is_byok`) it need not cover the model.
  Error responses use string `error.code` (`invalid_prompt`, `rate_limit_exceeded`, `permission_denied`, `server_error`) and a top-level canonical `error_type` (e.g. `authentication`).
  `url_citation` annotations carry `uncited: true` when a page was consulted rather than quoted inline.
- **OpenAI, 2026-12-29.** [Web search](https://developers.openai.com/api/docs/guides/tools-web-search),
  [Responses create](https://developers.openai.com/api/reference/resources/responses/methods/create) and
  [Pricing](https://developers.openai.com/api/docs/pricing). POST to `https://api.openai.com/v1/responses` with the bearer key,
  `tools: [{"type":"web_search","search_context_size":"low"}]`, `max_tool_calls: 1` and `store: false`.
  `max_output_tokens` caps total output including reasoning tokens for the whole response.
  Look for a completed `web_search_call` whose optional `action` is omitted or has `type: "search"` (not `open_page` or `find_in_page`),
  and also check `tool_usage.web_search.num_requests` for billable search count. One call can contain several search terms.
  $0.010 per call plus model tokens, including search content (a fixed 8,000 input tokens for `gpt-4o-mini` and `gpt-4.1-mini`). No dollar total.
  `gpt-4o-search-preview` and `gpt-4o-mini-search-preview` shut down 2026-07-23; `gpt-5-search-api` is Chat Completions only and always searches.
- **Both.** Read the assistant's `output_text` in `output[].content[]` and its `annotations` of type `url_citation` (title,
  URL and character range; on OpenRouter `start_index..end_index` can span prose, not only a Markdown link, so strip only HTTP(S) Markdown links).
  OpenAI requires visible, clickable inline citations when displayed. Freefall carries pages as far as
  the agent's report; the app's answer message still carries only speech. The token fields are `usage.input_tokens` and
  `output_tokens`. Holding two output rounds for OpenRouter (one total response budget for OpenAI), 12,000 tokens of Exa results
  (16,000 for OpenAI's unstated low context) and the rates of `price::UNKNOWN` ($4/$20 per 1M) is a high guess, not a provider limit:
  flagship OpenAI models such as `gpt-6.3-astra` ($8/$40) and `gpt-6-astra` ($10/$50) exceed `price::UNKNOWN`, as for regular thoughts.
  No second HTTP request after a search might have run (only pre-connect failures or 400/422 validation rejections of `reasoning`).
- **Streamed, 2026-12-31.** Both take `"stream": true`. The events are typed in [openai-python](https://github.com/openai/openai-python/tree/main/src/openai/types/responses)
  and in OpenRouter's `/openapi.yaml` (`StreamEvents`): `response.output_text.delta` with `delta`, `response.output_item.done` with the whole `item`, `error` with `code` at its
  top, and at the end `response.completed`, `response.incomplete` or `response.failed` with the whole `response`. OpenRouter's own search is an item `openrouter:web_search` with a
  `status`. Its guide ([basic usage](https://openrouter.ai/docs/api_reference/responses/basic-usage)) calls the last event `response.done`, and its examples leave `output` out or empty
  there, so the items are kept until then. The first paragraph is told once a search is `completed`; without such an item, as before, at the end. Whether OpenRouter really sends the item
  before the text is a guess until a real search shows it: no paid request was made.
  Against a made-up server at the pace measured on the phone (search 3.2 s, then 33 letters every 200 ms) a finding of 1,260 to 1,280 letters is told after 3.4 to 3.6 instead of 11.2 to 11.5 s.
- **Gemini, 2026-12-29.** [Grounding with Google Search](https://ai.google.dev/gemini-api/docs/google-search?generate-content=true),
  [GenerateContent](https://ai.google.dev/api/generate-content) and [Pricing](https://ai.google.dev/gemini-api/docs/pricing).
  POST to `/v1beta/models/{model}:generateContent` (or `/v1beta/interactions`) with `x-goog-api-key` and `google_search`.
  After 5,000 free monthly queries, $0.014 per distinct nonempty query for Gemini 3 and later, $0.035 per grounded prompt for 2.5.
  Google explicitly states that queries absent from `webSearchQueries` and `google_search_call` can still be billed. No documented single-query limit found.
- **xAI, 2026-12-29.** [Web search](https://docs.grok.com/developers/tools/web-search),
  [Citations](https://docs.grok.com/developers/tools/citations), [Tool usage](https://docs.grok.com/developers/tools/tool-usage-details),
  [Pricing](https://docs.grok.com/developers/pricing) and [Cost tracking](https://docs.grok.com/developers/cost-tracking).
  POST to `https://api.grok.com/v1/responses` with the bearer key and `web_search`. The output has `web_search_call` items
  and text with URL annotations (a label may replace a page title). $0.005 per successful call plus tokens.
  Divide `usage.cost_in_usd_ticks` by ten billion for the whole bill. `max_turns` counts turns, and a turn can run several
  tools in parallel. The [Responses reference](https://docs.grok.com/developers/rest-api-reference/inference/responses) lists
  `max_tool_calls` only in the response body schema, not as a request body parameter. Leave both uncapped providers off.
