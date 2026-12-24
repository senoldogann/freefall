# Free cloud (and zero-cost) LLM/VLM inference for a fast phone-control agent (as of 2026-12-24)

All provider pages below were fetched on 2026-12-24 unless a date is given. No sign-ups, no API keys, no live latency tests. Every latency figure is either a published benchmark or an estimate (marked as such).

Sizing used for calculations (assumption): text step = 2,250 input + 55 output ≈ 2,300 tokens. Heavy day = 250–1,500 steps (50–100 tasks × 5–15 steps), middle ≈ 750.

## 1. Free limits, free models, card requirement

### Takeaway
No single truly free cloud model is proven both fastest and large enough. Gemini Flash-Lite (about 500 requests/day per model, measured in October) and Gemma 4 (14,400/day) carry the volume, Groq is the fast but small lane (100 requests/day per model since December 2026), and Cerebras, GitHub Models, Mistral and Mercury are no longer usable.

### Cited Findings

Comparison table (free plan only):

| Provider / model | RPM | RPD | TPM | TPD | Card | Vision | Note |
|---|---|---|---|---|---|---|---|
| Gemini 3.5 and 3.1 Flash-Lite | 15 | 500 (each) | 250K | – | no | yes | measured 2026-10-21 |
| Gemini 3.8 / 3.6 / 3 Flash | 5 | 20 | 250K | – | no | yes | measured 2026-10-21 |
| Gemma 4 (Gemini API) | 30 | 14,400 | not reported | – | no | yes | third-party reading, Oct 2026 |
| Gemini Decision 1/2 | 200 | 10,000 | 50K | – | no | yes | choice/yes-no only, official |
| Gemini 4 Live | not set | not set | 65K | – | no | 1 FPS video | official |
| Gemini Live 1 | 5 | 20 | 65K | – | no | video | official |
| Gemini Live Duplex 1 | 5 | 5 | 65K | – | no | video | official, 1 session |
| Groq gpt-oss-120b / 20b / qwen3.8-27b | 10 | 100 (each) | 8K | 200K | no | qwen only | official |
| Cloudflare Workers AI | n/f | ≈90–800 steps (10,000 Neurons) | – | – | no | some | official |
| NVIDIA build.nvidia.com | ~40 (community) | none published | – | – | no | yes | prototyping only |
| OpenRouter `:free` | 20 | 50 (1,000 after ≥$10 bought) | – | – | no | some | official |
| SambaNova (gpt-oss-120b, gemma-4-31B) | 20 | 20 | – | 200K | no | gemma | official |
| Z.ai GLM-4.7-Flash / 4.5-Flash / 4.6V-Flash | unpublished | unpublished | – | – | no | 4.6V-Flash | ~1 concurrent (third party) |
| Cohere trial | 20 | 1,000/month | – | – | no | Command A Vision | official |

- Groq free table: gpt-oss-120b, gpt-oss-20b, qwen3.8-27b each 10 RPM / 100 RPD / 8K TPM / 200K TPD; limits are per organization; cached tokens do not count; the page's intro sentence confusingly calls the table "base limits for the Developer plan" — [Groq rate limits](https://console.groq.com/docs/rate-limits)
- Groq lowered the free limits in December 2026 (on 11 Dec the table still showed 30 RPM / 1,000 RPD) — [LuciQA, checked 2026-12-15](https://luciqa.com/blog/groq-free-tier-rate-limits/); [Vaaya, checked 2026-12-19](https://vaaya.ai/blog/free-llm-api)
- Cerebras: "Is there a permanently free tier? No." Only a $5 trial, 30 days, requiring a verified payment method. Trial limits: gpt-oss-120b 5 RPM, qwen-3.8-27b 300 RPM, 1M TPD — [Cerebras rate limits](https://inference-docs.cerebras.ai/support/rate-limits)
- Google no longer prints general per-model free limits for Flash/Flash-Lite/Gemma; they are shown per project in AI Studio and are not guaranteed — [Gemini rate limits](https://ai.google.dev/gemini-api/docs/rate-limits)
- AI Studio console reading on a free project, 2026-10-21: 3.8/3.6/3/2.5 Flash 5 RPM, 250K TPM, 20 RPD; 3.5 and 3.1 Flash-Lite 15 RPM, 250K TPM, 500 RPD; 2.5 Flash-Lite 10 RPM, 20 RPD; Gemma 4 30 RPM, 14,400 RPD; Pro models 0 — [imisofts](https://imisofts.com/blog/gemini-api-free-tier-limits/). Other blogs claim ~10 RPM / 1,500 RPD for Flash — contradicted by the console reading; see [klymentiev](https://klymentiev.com/blog/gemini-api-free-tier)
- Official free-tier rows for Live and Decision models (as in the table) — [Gemini rate limits](https://ai.google.dev/gemini-api/docs/rate-limits)
- Free of charge on the Gemini API pricing page: Gemini Helium (launched 2026-12-18), Gemini 4 Hydrogen, 3.8 Flash, 3.6 Flash, 3 Flash, 3.5 Flash-Lite, 3.1 Flash-Lite, 2.5 Flash-Lite, Live models, Decision models, Robotics ER 2, Gemma 4 — [Gemini pricing](https://ai.google.dev/gemini-api/docs/pricing); launch date from [Vaaya](https://vaaya.ai/blog/free-llm-api). Free RPD for Helium and Hydrogen was not found.
- OpenRouter free models: 20 RPM; 50 RPD with less than $10 ever bought, 1,000 RPD with at least $10 — [OpenRouter limits](https://openrouter.ai/docs/api-reference/limits)
- OpenRouter free list on 2026-12-24 includes: google/gemma-4-31b-it, gemma-4-26b-a4b-it (vision, tools), nvidia/nemotron-3.5-super-vl (vision, tools, structured output; described as handling GUI screenshots), z-ai/glm-5.3 (text), nemotron-3-ultra, nemotron-3.5-lightning, particle-1 (vision) — [OpenRouter models API](https://openrouter.ai/api/v1/models)
- SambaNova free tier (no payment method): 20 RPM, 20 RPD, 200K TPD for gpt-oss-120b and gemma-4-31B-it — [SambaNova limits](https://docs.sambanova.ai/docs/en/models/rate-limits)
- Cloudflare: 10,000 Neurons/day free, reset daily; per-model neuron rates (per M input / output): gemma-4-26b 9,091 / 27,273; qwen3.8-27b 40,909 / 290,909; gpt-oss-120b 31,818 / 68,182; glm-4.7-flash 5,500 / 36,400; llama-4-scout 24,545 / 77,273. Some models (Kimi, GLM-5.x) require a paid method — [Cloudflare pricing](https://developers.cloudflare.com/workers-ai/platform/pricing/)
- NVIDIA: Developer Program members get free NIM endpoints "for prototyping"; production use needs AI Enterprise — [NVIDIA NIM FAQ](https://docs.api.nvidia.com/nim/docs/product). Credits were replaced by rate limits (NVIDIA staff statement, Sep 2025, older than 3 months); ~40 RPM is community-reported, not published — [Aliteq](https://aliteq.com/nvidia-build-free-hosted-models), [freellmapi](https://freellmapi.co/nvidia-nim-rate-limit)
- Z.ai pricing lists GLM-4.7-Flash, GLM-4.5-Flash, GLM-4.6V-Flash as Free — [Z.ai pricing](https://docs.z.ai/guides/overview/pricing). One concurrent request on the free tier (third party, early 2026, older than 3 months) — [toolnavs](https://toolnavs.com/en/article/1100-zai-released-glm-47-flash-weights-and-api-free-tier-1-concurrency-and-launched-f)
- Cohere trial key: 20 RPM per chat model, 1,000 calls/month — [Cohere limits](https://docs.cohere.com/docs/rate-limits)
- Mistral: Free mode has no API usage; model requests fail with HTTP 402 — [Mistral limits docs](https://docs.mistral.ai/deployment/ai-studio/tier). Some third-party pages still claim a free API (contradicts official).
- GitHub Models fully retired on 2026-07-30 — [GitHub Docs](https://docs.github.com/en/github-models/use-github-models/prototyping-with-ai-models)
- Inception Mercury: new accounts get 100M free tokens without card; free rate limits 1,000 RPM, 1M input TPM — but **the Mercury API is winding down and only available through 2026-12-28** — [Inception get started](https://docs.inceptionlabs.ai/get-started/get-started), [rate limits](https://docs.inceptionlabs.ai/get-started/rate-limits)
- Hugging Face: free users get no monthly Inference Providers credits — [HF pricing](https://huggingface.co/docs/inference-providers/pricing)
- Ollama Cloud: pricing now shows pay-as-you-go ($0 base, per-token credits), Pro $20, Max $100; no free cloud allowance is listed — [Ollama pricing](https://ollama.com/pricing)
- OpenCode Zen: free models exist, but "Free-tier chat models require OpenCode"; other clients must use paid models — [OpenCode Zen](https://opencode.ai/docs/zen)
- Alibaba Model Studio: new-user quota only, Singapore region, 90 days, then pay-as-you-go unless "Free Quota Only" is enabled — [Alibaba free quota](https://www.alibabacloud.com/help/en/model-studio/new-free-quota)
- xAI: no free API tier appears on its models page — [xAI models](https://docs.x.ai/docs/models)
- Smaller/newer: Vaaya (a blog publisher's own gateway) offers gpt-oss-120b, DeepSeek V4.1 Flash, Gemma 4 26B up to 200K tokens/day without card — [Vaaya](https://vaaya.ai/blog/free-llm-api). ModelScope reportedly 2,000 calls/day (real-name requirement unclear) — aggregator only, [freellm.net](https://freellm.net/free-llm-api-keys).

### Inferences
- Groq at ~2,300 tokens/step: TPM allows ~3 steps/min per model, TPD ~86 steps/day per model (RPD cap 100). Three models ≈ 260 steps/day ≈ 26 ten-step tasks.
- Cloudflare text steps/day at this sizing: qwen3-30b-a3b ≈ 820, glm-4.7-flash ≈ 690, gemma-4-26b ≈ 450, gpt-oss-120b ≈ 130, qwen3.8-27b ≈ 90.
- Flash-Lite 3.5 + 3.1 ≈ 1,000 steps/day, which covers the middle estimate (750) but not 1,500.
- Extra keys in one Google project or Groq org add no quota.

### Gaps
- Gemma 4 TPM on the free Gemini API: not found. Gemma 4 limits are not on Google's public page.
- Current (December) AI Studio values for Flash-Lite, and free limits for Helium/Hydrogen: only visible in a logged-in console.
- Cloudflare requests/minute and NVIDIA per-model limits: not fetched / not published.
- Z.ai official free limits: not public.

## 2. Vision, tool calling / strict JSON, prompt caching

### Takeaway
Vision plus tools/JSON is available free on Gemini, Gemma 4, Groq Qwen 3.8, Cloudflare and OpenRouter. Caching helps quota mainly on Groq (gpt-oss only, cached tokens not counted); on Gemini cached input still counts toward TPM.

### Cited Findings
- Groq strict mode (`strict: true`, constrained decoding) supports gpt-oss-20b, gpt-oss-120b, qwen3.8-27b — [Groq structured outputs](https://console.groq.com/docs/structured-outputs)
- Groq vision: qwen3.8-27b, max 3 images, each image = 2,048 input tokens, tool use and JSON mode — [Groq vision](https://console.groq.com/docs/vision)
- Groq prompt caching: automatic, only gpt-oss models, exact prefix, 50% price discount, meant to reduce latency — [Groq prompt caching](https://console.groq.com/docs/prompt-caching); cached tokens do not count toward limits — [Groq rate limits](https://console.groq.com/docs/rate-limits)
- Gemini supports JSON-schema structured output (a subset of JSON Schema) — [Gemini structured output](https://ai.google.dev/gemini-api/docs/structured-output)
- Gemini computer-use tool covers browser, mobile and desktop; models: Carbon, Neon, Helium, Hydrogen, 3.8 Flash, 3.5 Flash-Lite, 3 Flash Preview — [computer use](https://ai.google.dev/gemini-api/docs/computer-use)
- Gemini TPM counts cached input 1:1 — [rate limits](https://ai.google.dev/gemini-api/docs/rate-limits). Flash-Lite free tier lists context caching as not available — [pricing](https://ai.google.dev/gemini-api/docs/pricing)
- Thinking: 3.5 and 3.1 Flash-Lite default to `minimal`; Helium defaults to `high` (set minimal) — [Gemini thinking](https://ai.google.dev/gemini-api/docs/thinking)
- Gemini Decision 2/1: multimodal yes/no, choice and score questions, no generated text, several questions in one pass with nearly flat latency; free of charge — [Decisions API](https://ai.google.dev/gemini-api/docs/decisions), [pricing](https://ai.google.dev/gemini-api/docs/pricing)
- Cloudflare gemma-4-26b and qwen3.8-27b support function calling and vision — [Gemma 4 model page](https://developers.cloudflare.com/workers-ai/models/gemma-4-26b-a4b-it/), [Qwen model page](https://developers.cloudflare.com/workers-ai/models/qwen3.8-27b/)
- Ollama cloud models do not support structured outputs — [Ollama cloud](https://docs.ollama.com/cloud)

### Inferences
- Many steps are "pick element N" decisions; a Decision model (10,000 free requests/day, 50K TPM ≈ 20 steps/min) could serve them, with a generative model only when text must be typed. Untested.
- Keep system prompt and tool schema as a fixed prefix to benefit from Groq caching.

### Gaps
- Gemini implicit-cache behavior on the free tier at 2–3k prompts: not verified.
- Decision API max number of choices and latency: not checked.

## 3. Speed and time per step

### Takeaway
No published number measures our exact small prompt. Artificial Analysis (AA) latencies are far higher than one would hope (4.5 s for Flash-Lite), so a one-evening benchmark with the owner's own keys is needed to settle the latency ranking.

### Cited Findings
- AA time to first answer token: Gemini 3.5 Flash-Lite 4.46 s, 3.1 Flash-Lite 4.72 s (Google API) — [AA 3.5 FL](https://artificialanalysis.ai/models/gemini-3-5-flash-lite), [AA 3.1 FL](https://artificialanalysis.ai/models/gemini-3-1-flash-lite). Other trackers report 7–12 s — [Dataconomy](https://dataconomy.com/ai-models/gemini-3-5-flash-lite/)
- AA gpt-oss-120b: 1.52 s (low effort), 9.18 s (high), median across providers — [AA](https://artificialanalysis.ai/models/gpt-oss-120b); at High, Cerebras 1.55 s, Groq 3.96 s — [AA providers](https://artificialanalysis.ai/models/gpt-oss-120b/providers)
- AA Qwen3.8 27B: 4.44 s non-reasoning, ~20 s low/medium effort (Alibaba API) — [AA](https://artificialanalysis.ai/models/qwen3-8-27b)
- AA Gemma 4 26B A4B: 1.33 s non-reasoning, 20 s reasoning (median) — [AA](https://artificialanalysis.ai/models/gemma-4-26b-a4b). Gemma 4 31B: 3.39 s non-reasoning (median), 38.9 s reasoning on Google's API — [AA](https://artificialanalysis.ai/models/gemma-4-31b-non-reasoning)
- Groq advertised speeds: gpt-oss-120b ~500 t/s, gpt-oss-20b ~1,000, qwen3.8-27b ~450 — [Groq models](https://console.groq.com/docs/models)
- Cerebras advertised ~3,000 t/s gpt-oss-120b, ~1,850 t/s Qwen (not free) — [Cerebras models](https://inference-docs.cerebras.ai/models/overview)
- Gemma 4 31B via Gemini API: forum reports of frequent HTTP 500s (dates unclear) — [Google AI forum](https://discuss.ai.google.dev/t/constant-500s-on-gemma-4/140940)

### Inferences
Estimated time for one step (≈2.3k in, ≈55 visible out), network included only roughly; all are estimates:

| Route | Estimate | Basis |
|---|---|---|
| Groq gpt-oss (low) | ~0.5–1.5 s | 500–1,000 t/s; AA 1.52 s median across providers as upper guide |
| Groq qwen3.8 (no reasoning) | ~0.5–1.5 s | 450 t/s; TTFT on Groq not found |
| Gemini 3.5 Flash-Lite minimal | ~1–4.5 s | AA 4.46 s is the measured upper figure (different workload) |
| Gemma 4 26B no reasoning | ~1.5–4 s | AA 1.33 s median on other hosts; Google endpoint unmeasured |
| Cloudflare | unknown | no benchmark found |
| Local Mac, Gemma 4 E2B | ~1.7 s cold prompt | see section 7 |

- Reasoning must be off/minimal everywhere; default-reasoning models take 10–40 s per step.
- A 10-step task is ~5–15 s of inference on Groq versus ~10–45 s on Flash-Lite.

### Gaps
- TTFT/throughput for Groq, NVIDIA, Cloudflare, Z.ai free endpoints at small prompts: not found.
- Latency from the owner's location: not measurable without keys.

## 4. Quality for agentic UI work

### Takeaway
Gemini 3.5 Flash-Lite and Qwen 3.8 27B have good vendor-reported desktop computer-use scores; no independent mobile benchmark exists for any free model.

### Cited Findings
- Gemini 3.5 Flash-Lite OSWorld-Verified 74.0% (Google-reported; Gemini 3 Flash 65.1%) — [BenchLM](https://benchlm.ai/benchmarks/osworld-verified)
- Qwen3.8 27B OSWorld-Verified 84.3% (Alibaba model card) — [Village LLM Atlas](https://atlas.village.dev/benchmarks/osworld-verified)
- Gemma 4 31B 58.5% is only an estimate (±8.4) — [benchgap](https://benchgap.net/b/osworld-verified/current)
- AndroidWorld is saturated (>90% for top frameworks); MobileWorld is harder, and fine-tuned Qwen-UI-Agent-27B (not a free hosted API as far as found) reports 82.1% on its GUI-only subset — [MobileWorld](https://arxiv.org/html/2512.19432v1), [Qwen-UI-Agent report](https://arxiv.org/pdf/2607.28227)

### Inferences
- For compact accessibility-tree steps, gpt-oss-120b, Qwen 3.8 and Flash-Lite are likely adequate; 2–4B local models are noticeably weaker.
- OSWorld is a desktop benchmark, and vendor scores are not comparable across harnesses.

### Gaps
- No AndroidWorld score for any free model; no tool-calling benchmark table gathered for them.

## 5. Data policy and country restrictions

### Takeaway
Gemini's free tier trains on your content with human review (except for users in EEA/Switzerland/UK), which matters because phone screens contain private data; Groq, Cloudflare and local inference do not retain it by default.

### Cited Findings
- Gemini unpaid: content used to improve Google products; human reviewers may read it; "Do not submit sensitive, confidential, or personal information" — [Gemini terms](https://aistudio.google.com/docs/terms)
- In EEA/Switzerland/UK the paid-data terms apply even to unpaid use; but "You may use only Paid Services when making API Clients available to users in the EEA, Switzerland, or the United Kingdom"; users must be 18+, and use is for professional/business purposes, "not for consumer use" — [same terms](https://aistudio.google.com/docs/terms)
- Türkiye is on the available-regions list — [available regions](https://aistudio.google.com/docs/available-regions)
- Groq: inference data not retained by default (may be logged up to 30 days for reliability/abuse); Zero Data Retention can be enabled by all customers; data stored in the US — [Groq your data](https://console.groq.com/docs/your-data)
- Cloudflare Workers AI: zero data retention for standard inference — [data usage](https://developers.cloudflare.com/workers-ai/platform/data-usage/)
- NVIDIA trial terms: User Content is used to improve NVIDIA products including AI models, and you agree not to include confidential or personal data — [NVIDIA API Trial Terms](https://assets.ngc.nvidia.com/products/api-catalog/legal/NVIDIA%20API%20Trial%20Terms%20of%20Service.pdf)
- OpenRouter: account setting controls routing to providers that train, separately for free models — [privacy](https://openrouter.ai/docs/features/privacy-and-logging)
- Ollama cloud: zero retention, never trains (but no free cloud allowance) — [FAQ](https://docs.ollama.com/cloud/faq)

### Inferences
- Route screens with messages, banking or passwords to Groq (ZDR on), Cloudflare or the local Mac, never to Gemini free or NVIDIA.
- A personal single-user app in the EEA/UK sits in a grey zone under Google's "API Clients" clause.

### Gaps
- Z.ai API data terms (governed by a separate DPA) and country lists for Groq, Cloudflare, NVIDIA, Z.ai: not checked.

## 6. Real-time options (Gemini Live API)

### Takeaway
Free real-time video+audio sessions with function calling exist; Gemini 4 Live has no published free RPM/RPD cap (only 65K TPM), but video is capped at 1 frame/s and latency is unmeasured.

### Cited Findings
- Free rows: Live 1 5 RPM / 65K TPM / 20 RPD (5 concurrent sessions); Live Duplex 1 1 session / 5 RPM / 65K TPM / 5 RPD; Gemini 4 Live RPM and RPD "Not set", 65K TPM; no row found for 3.8 Live — [rate limits](https://ai.google.dev/gemini-api/docs/rate-limits)
- Video frames are sent as images at max 1 FPS; audio-only sessions 15 min, audio+video 2 min unless session-management techniques (compression/resumption) are used — [Live capabilities](https://ai.google.dev/gemini-api/docs/live-api/capabilities), [session management](https://ai.google.dev/gemini-api/docs/live-api/session-management)
- Live models support (async) function calling; some support "proactive video" — [Live capabilities](https://ai.google.dev/gemini-api/docs/live-api/capabilities)
- Free Live use is also used to improve Google products — [pricing](https://ai.google.dev/gemini-api/docs/pricing)

### Inferences
- A persistent Gemini 4 Live session receiving the accessibility tree as text and answering with function calls could avoid per-request RPD limits (65K TPM ≈ 28 steps/min if context did not accumulate, which it does). Experimental.
- 1 FPS means up to 1 s of extra delay before the model sees a UI change if streaming video; sending a screenshot on demand is better.

### Gaps
- Live latency and whether text-only output is allowed on current models: not found.

## 7. Zero-cost self-hosting (Mac mini / MacBook M4, 16 GB)

### Takeaway
Unlimited, private and offline-capable, but only small models: Gemma 4 E2B MLX 4-bit is about 1.7 s per text step by arithmetic; larger ones take 6 s or more.

### Cited Findings
- M4 16 GB MLX measurements (generation / prompt t/s, RAM): Gemma 4 E2B 4-bit 64.5 / 2,249, 3.4 GB; Qwen 3.5 4B 4-bit 38.1 / 363, 2.9 GB; Qwen 3.5 9B 4-bit 21.1 / 224, 5.6 GB; Gemma 4 E4B 8-bit 19.2 / 601, 8.4 GB; Gemma 4 26B 3-bit ran out of memory above ~200-token prompts — [local-llm test repo](https://github.com/tuanphungcz/local-llm-testing-result-16gb-mac-mini-m4) (test date not stated; may be older than 3 months)
- Gemma 4 E4B ~30–34 t/s generation in other tests — [Petronella](https://petronellatech.com/ai/llm-benchmarks/hardware/mac-mini/), [InsiderLLM](https://insiderllm.com/guides/best-local-llms-mac-2026/)
- Tailscale Personal plan is $0, "free forever", unlimited user devices — [Tailscale pricing](https://tailscale.com/pricing)

### Inferences
- Time per 2,000-in / 50-out step: Gemma 4 E2B ≈ 0.9 + 0.8 = 1.7 s; Qwen 3.5 4B ≈ 5.5 + 1.3 = 6.8 s; Gemma 4 E4B 8-bit ≈ 3.3 + 2.6 = 5.9 s. Prefix caching of the fixed prompt would reduce these.
- Sensible role: private fallback for simple steps and sensitive screens.
- On the same LAN the iPhone can find it via Bonjour; away from home via Tailscale.

### Gaps
- No vision (screenshot) timing on M4 16 GB; no UI-agent accuracy for these small models; Bonjour setup not researched.

## 8. Ranked shortlist

### Takeaway
Use a router, not one provider: Groq first for speed until it returns 429, Gemini Flash-Lite as the capacity backbone, Cloudflare as the independent third. For sensitive screens skip Gemini.

### Cited Findings
- Limits and capabilities used here are cited in sections 1–5: [Groq](https://console.groq.com/docs/rate-limits), [Gemini console reading](https://imisofts.com/blog/gemini-api-free-tier-limits/), [Cloudflare](https://developers.cloudflare.com/workers-ai/platform/pricing/).

### Inferences
Text steps:

| Rank | Route | Steps/min | Steps/day | Est. latency |
|---|---|---|---|---|
| Primary (backbone) | Gemini 3.5 Flash-Lite, then 3.1 Flash-Lite, thinking minimal | 15 each | 500 + 500 | 1–4.5 s |
| Second (speed lane, use first while it lasts) | Groq gpt-oss-120b → gpt-oss-20b → qwen3.8-27b | ~3 each | ~86 each, ~260 total | 0.5–1.5 s |
| Third | Cloudflare glm-4.7-flash or gemma-4-26b | provider RPM not checked | ~690 / ~450 | unknown |

Screenshot steps:

| Rank | Route | Steps/min | Steps/day | Est. latency |
|---|---|---|---|---|
| Primary | Gemini 3.5 Flash-Lite (3.1 as overflow) | 15 | 500 (+500), shared with text | 1–4.5 s+ |
| Second | Groq qwen3.8-27b (≈4.1k tokens/step) | ~2 | ~48 | ~1 s |
| Third | Cloudflare gemma-4-26b (independent, no retention) | not checked | a few hundred at most | unknown |

- Also worth testing: Gemma 4 on Gemini API (30 RPM, 14,400/day; reliability and latency doubtful, same Google key so not independent); Gemini Decision 2 for tap-selection steps (10,000/day); NVIDIA NIM (no published daily cap; trains on data); OpenRouter free (50/day, last resort); local Mac Gemma 4 E2B (unlimited).
- Total free capacity of the three text routes ≈ 1,700 steps/day on paper, above the 1,500 worst case, only if Flash-Lite limits still match October.

### Gaps
- The ranking by latency is not proven. Required test: 30 real steps each on Groq gpt-oss-20b/120b, Groq Qwen, Gemini 3.5/3.1 Flash-Lite, Gemma 4, Decision 2, Cloudflare, NVIDIA; record TTFT, total time, valid-JSON rate and correct action.
- The owner's country is not known; it changes the Gemini data terms.
