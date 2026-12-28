# providers

Researched 2026-12-25. Every claim names its source; `unclear` means the sources did not settle it.

Keep the Claude plan through the local Claude Code CLI as the default brain. Anthropic documents it for own use, and it is the fastest route measured in this project (0.69 to 0.8 s per decision). Watch two things: this Mac's sign-in ends between 29 December and 1 January, and `--bare`, which ignores the plan sign-in, will become the default for `claude -p`.

Two more brains need little code. One is the Claude API, since Team, Max and Ultra plans include monthly API credits. The other is OpenAI's Responses API, which officially accepts a ChatGPT plan in locally hosted apps. Drop Gemini CLI/Antigravity, Private Cloud Compute and a local main brain.

Decision models answer in roughly 0.1 to 0.3 s but write no text and no plan. They don't replace Sonnet as the brain. They fit the safety judge and the repair of a missed control name, once they pass Freefall's own Turkish cases.

Build three modes as a rule table in code: Hep sor, Akıllı (default), Tam yetki. No mode skips the payment question, types passwords, changes security settings or presses Freefall's own buttons. Close four holes in today's gate first.

## Recommendation

**1. Before the sign-in ends (29 December)**
- Renew the Claude sign-in, or create a one-year token with `claude setup-token`. Keep the token in the Mac's Keychain and pass it to the brain process as CLAUDE_CODE_OAUTH_TOKEN (`brain.rs` clears the environment). Never send it to the phone.
- At start, read the init message and refuse to run if `apiKeySource` is not `none`. Otherwise a stray API key silently changes who pays.
- Use the stable update channel. Prepare `--safe-mode --system-prompt` as the replacement for the day `--bare` becomes the default. It switches off the owner's guard hooks for that one process, which has no tools, so ask the owner first.

**2. Close the gate's holes, independent of modes**
- Refuse every press, link and setting inside `dev.freefall.app`, its Live Activity, its Shortcut and its page in Settings.
- Treat `touch X Y` and nameless controls as a risk of unknown kind.
- Give settings switches a risk of their own.
- Add the kinds Publish, React (follow, like, join), Setting, Connection, Security, Secret, Install, Account and Grant, in Turkish and English.
- Mask one-time codes, card numbers and IBANs before the screen goes to the model. Never type the phone passcode outside the lock screen.

**3. Three modes**

Each answer of the judge has a fixed meaning:
- **Hep sor:** every step that changes something asks.
- **Akıllı (default):** asked for = go, unsure = ask, not asked for = refuse.
- **Tam yetki:** asked for or unsure = go, not asked for = still refuse. That keeps a hostile page from using the owner's freedom.

The table below overrides the judge. "Named" means the owner's words name it and exactly one match is on the page. "Card" means a question with who, what, the full text or amount; no answer in 45 s means no. "Hand over" means the agent opens the page and the owner does the last step.

| Kind | Hep sor | Akıllı | Tam yetki |
|---|---|---|---|
| Read, open, search | free | free | free |
| Send message, mail, file, location | card | free for one named person, with only what the owner dictated, once; card for groups, new numbers, several recipients, links or attachments the owner did not mention | free if named; card above 3 recipients or if the text holds a code, card number, IBAN or password |
| Call | card | free if named, else card | free if named, else card |
| Emergency number | hand over | hand over | hand over |
| Pay, order, book, paid subscription | card with Face ID | card with Face ID | card with Face ID |
| Bank transfer, trading, crypto, loan | hand over | hand over | hand over |
| Delete | card | free for one named thing that can be restored; else card with the count | free up to 10 restorable things; card for final deletion, 'all', or removing an app |
| Publish post, story, comment, review | card | card with account and full text | free if dictated for a named account, else card |
| Follow, like, join | card | free for one named account or post | free up to 5 named |
| Same in bulk | refuse | refuse | refuse |
| Brightness, volume, Focus and similar | card | free if asked | free |
| Wi-Fi, Airplane Mode, VPN, Developer Mode, restart | card | card: 'bağlantım kopar' | card |
| Face ID, passcode, Apple Account, Find My, Stolen Device Protection, profiles, erase | hand over | hand over | hand over |
| Passwords, codes, card numbers | hand over | hand over | hand over |
| Install app | card | card with name, developer, price | free if named and free of charge (iOS still wants the side button) |
| Sign in | card | card | free if named and filled by AutoFill or a passkey |
| Create account, accept terms, sign out, change e-mail | card | card | card |
| Close account | hand over | hand over | hand over |
| iOS permission sheets | card | refuse tracking and notifications, card for others | only 'once' or 'while using', never 'always' |
| Planned work with nobody there | read only | only the recipient, text and time named when it was planned; never pay, publish, delete or accounts | same as Akıllı |

On X, hand over likes, because its rules forbid automated ones. Banking, broker, authenticator and password apps are closed until the owner opens each one.

- **Switching:** only by hand in the app. Tam yetki needs Face ID (`LAContext`, plus `NSFaceIDUsageDescription`, which is missing), lasts for one task or 30 minutes, then returns to Akıllı. The mode travels with each task over the authenticated channel, never as text to the model.
- **Before a payment press:** read the page again and compare amount and recipient with the card.
- **Stopping:** two refusals in a row or five in a task end the task with an explanation. Stop stays outside the model's loop, as it is now.
- **Showing it:** a chip on the home screen with word and symbol: `lock.fill`, `checkmark.shield.fill`, `shield.slash.fill`. In Tam yetki the Live Activity stays tinted and shows the time left. History says what was done without asking.
- **Judge prompt:** keep Sonnet. Replace the general text by one rule per kind with two examples and two counterexamples, and hand it facts computed by code (recipient, count, amount, restorable or not).

**4. Settings screen 'Beyin'**
- **Rows by kind:** Aboneliklerin (Claude, ChatGPT), API anahtarların (Claude, OpenAI, others), Bu Mac'te (Ollama), Telefonda (Apple).
- **Each row shows:** state (hazır, oturum kapalı, kurulu değil, sınır doldu 14:30'a kadar, oturum 29 Aralık'ta bitiyor), measured median speed, 'planına dahil' or 'kullandıkça öde', and one line on where the text goes.
- **'Dene'** runs five synthetic decisions and shows speed and right answers.
- **Keys:** typed on the phone, checked, then stored in the Mac's Keychain; the app shows only the last four characters.
- **At a limit:** never switch silently. Say which limit and when it resets, and offer the other ready brains as buttons.
- **Safety judge:** a separate row that can change its model but cannot be switched off.

**5. Order of the adapters**
1. Claude Code, finished with limit and expiry reporting.
2. Claude Messages API with threads and caching.
3. OpenAI Responses over WebSocket for ChatGPT plan, OpenAI key and xAI.
4. One generic chat adapter for Gemini, OpenRouter, Ollama and LM Studio, marked experimental.

**6. Decision models last**
Run experiment 3 first. Only if it passes, offer 'Hızlı güvenlik kontrolü' as an option, off by default. Do not use one as the brain.

## Findings

- **Using `claude -p` and the Agent SDK with a Claude plan is allowed for own use and counts against the normal plan limits. The separate SDK credit announced for June was paused.** (verified, official, 2026-10-30, the plan rests on it)
  Update June 15, 2026: 'For now, nothing has changed: Claude Agent SDK, claude -p, and third-party app usage still draw from your subscription limits.' Update October 7, 2026: 'when you're signed in with your Claude plan, the Claude Agent SDK and claude -p still draw from your subscription limits.'
  Source: https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan
- **Not allowed: offering Claude.ai login inside an own app, sending other people's requests through plan credentials, or collecting and passing on Claude.ai tokens. Signing in to the unmodified Claude Code binary with one's own plan is explicitly fine. So the plan's token must never reach the phone app.** (verified, official, read 2026-12-25, the plan rests on it)
  'Anthropic does not permit third-party developers to offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users ... developers may not collect, store, or intermediate Claude.ai credentials or session tokens.' And: 'Nor does it prevent an end user from signing in to the unmodified Claude Code binary with their own Claude subscription.' The Consumer Terms forbid automated access except with an API key 'or where we otherwise explicitly permit it'.
  Source: https://code.claude.com/docs/en/legal-and-compliance ; https://www.anthropic.com/legal/consumer-terms
- **A future Claude Code release will make `--bare` the default for `-p`. Bare mode never uses the plan sign-in, so the current brain process would stop working after such an update. No date is published.** (verified, official, read 2026-12-25, the plan rests on it)
  '--bare is the recommended mode for scripted and SDK calls that don't need hooks, and will become the default for -p in a future release.' And: 'In this mode, Claude Code doesn't use your claude.ai login, your Console login, or the CLAUDE_CODE_OAUTH_TOKEN variable.'
  Source: https://code.claude.com/docs/en/headless#start-faster-with-bare-mode
- **The route Anthropic names for plan users is `--safe-mode` with `-p` and `--system-prompt`. It switches off CLAUDE.md, memory, skills, hooks and MCP servers but keeps the plan sign-in.** (verified, official, 2026-08-17, the plan rests on it)
  Boris Cherny (collaborator) on issue 38022: '--safe-mode starts Claude Code with CLAUDE.md, auto memory, rules, skills, hooks, plugins, and MCP servers all disabled while authentication (including OAuth/keychain sign-in) works normally. Combine it with -p and, if you want a fully controlled prompt, --system-prompt.' It also disables the owner's guard hooks for that process, so this needs the owner's yes.
  Source: https://github.com/anthropics/claude-code/issues/38022
- **A stored sign-in ends on a day of its own and does not get longer by being used.** (verified, official and measured, 2026-12-25, the plan rests on it)
  The service reads the day every day (B4).
  Source: https://code.claude.com/docs/en/authentication#check-when-a-stored-login-ends
- **`claude setup-token` creates a one-year token for scripts that uses the plan. It is passed as CLAUDE_CODE_OAUTH_TOKEN and outranks the normal login. It fits an always-on service better than the short browser login.** (verified, official, read 2026-12-25)
  'For CI pipelines, scripts, or other environments where interactive browser login isn't available, generate a one-year OAuth token with claude setup-token ... requires a Pro, Max, Ultra, Team, or Enterprise plan.' `mac/src/brain.rs` clears the environment, so the variable would have to be passed on explicitly.
  Source: https://code.claude.com/docs/en/authentication#generate-a-long-lived-token ; mac/src/brain.rs
- **The running `claude -p` process already reports what a settings screen needs: plan limit warnings with a reset time, and whether an API key or the plan is in use. `brain.rs` ignores both today.** (verified, sdk, read 2026-12-25)
  SDKRateLimitEvent: type 'rate_limit_event' with rate_limit_info { status: 'allowed' | 'allowed_warning' | 'rejected', resetsAt, utilization, errorCode }. The init message carries apiKeySource; 'none' means 'No API key. The session authenticates another way, such as a claude.ai login'.
  Source: https://code.claude.com/docs/en/agent-sdk/typescript
- **Max, Ultra and Team plans include monthly API credits, so an API key can be used without extra payment. The credits cover the Messages API, and `claude -p` when it runs with a key. They must be claimed by an owner of the plan.** (verified, official, updated in the week of 2026-12-25, the plan rests on it)
  Max $100, Ultra $200, Team $20 per Standard seat and $100 per Premium seat, pooled and capped at $500. 'No payment method needed.' On Team, a Primary Owner or Owner must link a Console organization. Pro is not eligible.
  Source: https://support.claude.com/en/articles/17154008-monthly-api-credits-for-max-ultra-and-team-plans
- **Claude API prices per million tokens: Sonnet 5.6 $2 in, $10 out, $0.10 cached. Haiku 5.5 $0.10 in, $0.50 out, $0.01 cached. A 2,500-token turn with a 30-token answer costs at most about $5.30 (Sonnet) or $0.27 (Haiku) per 1,000 turns, thinking not counted. Prompts from 512 tokens can be cached. Message threads (beta) send only the new part of a conversation.** (verified, official, read 2026-12-25)
  Pricing table and cache minimums as published. On threads: 'requests are smaller, and time to first token stays lower and steadier as the conversation grows' (header message-threads-2026-08-12, plan for 5 minutes of life). The per-1,000 figures are my arithmetic.
  Source: https://platform.claude.com/docs/en/about-claude/pricing ; https://platform.claude.com/docs/en/build-with-claude/prompt-caching ; https://platform.claude.com/docs/en/build-with-claude/message-threads
- **The iPhone app can call Claude directly, without the Mac and without a key in the app, through Anthropic's Swift package and Apple's App Attest. Usage is billed to a Console workspace.** (verified, official, 2026-12-21)
  'The app ships no API key, and there is no proxy for you to operate.' Tokens 'expire after 1 hour, and can only send messages and count tokens'. It needs the App Attest capability, Team ID and bundle ID registered in the Console (admin role), and a physical device. The package ClaudeForFoundationModels is beta, version 0.2.4 of 2026-12-21.
  Source: https://platform.claude.com/docs/en/manage-claude/app-attest ; https://github.com/anthropics/ClaudeForFoundationModels
- **OpenAI officially lets open-source and locally hosted apps spend a ChatGPT plan's limits through Sign in with ChatGPT and the normal Responses API. Go, Plus, Pro and Business plans are named; Free is not.** (verified, official, read 2026-12-25, the plan rests on it)
  'These docs explain ChatGPT plan usage for open-source and locally hosted apps.' Register with client_id=dynamic_agent_client, redirect to 127.0.0.1, scopes 'offline_access resource.invoke chatgpt.tokens.use.direct', then POST https://api.openai.com/v1/responses with store:false and stream:true. WebSocket continuation works within the same connection. T3 Code, OpenCode, OpenClaw and Pi are listed as integrations.
  Source: https://developers.openai.com/siwc/token-sharing-open-source ; https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations ; https://learn.chatgpt.com/docs/sign-in-with-chatgpt
- **Codex app-server with a ChatGPT login still works for local apps, but OpenAI recommends moving to Sign in with ChatGPT.** (verified, official, read 2026-12-25)
  'If you've built a local or open-source application using Codex app-server authentication, you can continue using it, though we recommend migrating to Sign in with ChatGPT.' Transport is JSON lines over stdio by default. codex-cli 0.180.0 on this Mac reports 'Logged in using ChatGPT'.
  Source: https://learn.chatgpt.com/docs/app-server
- **Google's command line tools are not usable as Freefall's brain. Gemini CLI no longer serves free, Pro or Ultra accounts, and the terms of its successor Antigravity forbid the exact thing Freefall would do with it.** (verified, official, read 2026-12-25, the plan rests on it)
  Gemini CLI README: 'No free tier or Google AI plans ... moved to Antigravity CLI on June 18, 2026'. Antigravity terms forbid 'repurposing the Antigravity harness to act as a raw model proxy for an external agent loop or inference backend'. Headless use as a tool from another harness is allowed. Google AI Ultra in other apps works only in seven listed apps, in a pilot that ends 2027-01-09.
  Source: https://github.com/google-gemini/gemini-cli ; https://antigravity.google/terms ; https://aistudio.google.com/docs/google-ai-plan-in-other-apps
- **A Gemini API key works technically. In the EEA even free use falls under the paid data terms, so it is not used for training. But the terms exclude consumer use and require paid services when an app is made available to users in the EEA. Whether an app used only by its developer counts is unclear.** (verified, official, 2026-03-23, the plan rests on it)
  'for professional or business purposes, not for consumer use.' 'You may use only Paid Services when making API Clients available to users in the European Economic Area.' 'If you're in the European Economic Area ... the terms under How Google uses Your Data in Paid Services apply to all Services ... even though they are offered free of charge.'
  Source: https://ai.google.dev/gemini-api/terms
- **Data use of the key-based providers: OpenAI, xAI and the Claude API do not train on API data without permission. OpenAI keeps abuse logs up to 30 days, and xAI stores requests for 30 days. OpenRouter does not store prompts by default but adds another party and a 5.5 % fee on card purchases.** (verified, official, read 2026-12-25)
  OpenAI: 'data sent to the OpenAI API is not used to train ... retained for up to 30 days'. xAI: 'never trains on your API inputs or outputs without your explicit permission ... stored ... for 30 days'. OpenRouter: 'does not store your prompts or responses, unless you opt in' (or for flagged abuse); '5.5% ($0.80 minimum) fee on card credit purchases'. Its sign-in is OAuth PKCE that returns an API key. Anthropic commercial terms: 'Anthropic may not train models on Customer Content'.
  Source: https://developers.openai.com/api/docs/guides/your-data ; https://docs.grok.com/developers/faq/security ; https://openrouter.ai/docs/guides/privacy/data-collection ; https://openrouter.ai/docs/faq ; https://www.anthropic.com/legal/commercial-terms
- **Apple's `LanguageModel` protocol lets any server or local model sit behind LanguageModelSession on iOS 27. Private Cloud Compute is not realistic for Freefall: it needs the App Store Small Business Program and a managed entitlement, and is meant for App Store apps. The on-device model is free, private and covers Turkish, but has only 4 to 8K context and no reasoning.** (verified, official, read 2026-12-25, the plan rests on it)
  Eligible developers 'can use PCC in their apps distributed on the App Store, and test PCC features via TestFlight or ad hoc distribution'. Apple's table: on-device 'Unlimited', 'Reasoning: Not supported', '4-8K'; PCC 'Limit per day', '32K'. Turkish is in Apple's list of Apple Intelligence languages. PrivateCloudComputeLanguageModel and LanguageModelExecutor are in the iOS SDK's FoundationModels interface.
  Source: https://developer.apple.com/private-cloud-compute/ ; https://developer.apple.com/documentation/foundationmodels/adding-server-side-intelligence-with-private-cloud-compute ; https://support.apple.com/en-us/121115 ; FoundationModels.swiftinterface in Xcode
- **The project's own tests are the best speed evidence for this exact use. Sonnet 5.6 at low effort chose right in 40 of 40 Turkish decisions in 0.69 s, Haiku 5.5 in 40 of 40 in 0.59 s. Local Qwen3.5 4B reached 31 and Gemma 4 E2B 30 of 40. Haiku failed one of ten multi-step tasks and as judge let a wrong alarm be deleted.** (verified, code, 2026-12-24, the plan rests on it)
  docs/architecture.md, decision table; 'Claude's decision, network included: 0.8 s'. Comment in mac/src/consent.rs: 'The smaller Haiku was faster, but let the 09:50 alarm be deleted when the owner had said 06:41.' I tried to time first token separately; the Mac's bash-guard hook blocked that run, so I did not repeat it.
  Source: docs/architecture.md ; mac/src/consent.rs
- **Market-wide median time to first token, useful for ranking only because it mixes long prompts and all effort levels: Gemini 3.5 Flash-Lite 0.45 s, Gemini 3.1 Flash-Lite 0.51 s, Grok 4.7 0.90 s, Haiku 5.5 1.18 s, GPT-6 Luna 1.29 s, Sonnet 5.6 2.14 s, GPT-6.1 Sol 2.26 s, gpt-oss-120b on Groq 0.13 s.** (verified, measurement, 2026-12-25)
  P50 values shown on OpenRouter's model pages, with throughput of 203, 150, 66, 154, 112, 106, 46 and 544 tokens per second. A 30-token answer adds about 0.05 to 0.65 s. Freefall's own Sonnet figure is about three times better than the market median, which shows how much prompt size and effort matter.
  Source: https://openrouter.ai/google/gemini-3.5-flash-lite ; https://openrouter.ai/anthropic/claude-sonnet-5.6 ; https://openrouter.ai/anthropic/claude-haiku-5.5 ; https://openrouter.ai/openai/gpt-6-luna ; https://openrouter.ai/x-ai/grok-4.7
- **Raycast ships the same setup as Freefall and its settings are the best pattern to copy: a switch 'Local AI Subscriptions', one row per account with plan and state, usage windows with reset times, and no silent switch to another provider.** (verified, official, read 2026-12-25)
  'Your prompts go straight from the provider's tool on your machine to Anthropic or OpenAI, never through Raycast's servers. Raycast never sees or stores your Claude or ChatGPT credentials.' Row states: 'connected with your plan title, signed out, or not installed'. 'Raycast doesn't switch you to Raycast AI credits automatically.'
  Source: https://manual.raycast.com/ai/bring-your-own-subscription
- **Good key screens verify before saving, let a key be switched off without deleting it, mark models that use an own key, link to the provider's console, and say in one sentence why a provider failed. OpenAI also asks for a visible 'Using ChatGPT plan' label and a 'Manage usage' link.** (verified, official, read 2026-12-25)
  Raycast: 'click Verify ... Once verified, click Save', plus a toggle and a key icon. BoltAI: '... didn't accept this API key', '... is limiting requests from this key', 'Couldn't reach ...', and a choice between 'Always include latest models' and 'Use selected models only'. OpenAI: display 'Using ChatGPT plan' near the model selector and make 'Manage usage' the primary action at a limit.
  Source: https://manual.raycast.com/ai/bring-your-own-key ; https://help.boltai.com/articles/9231276-add-an-ai-provider ; https://developers.openai.com/siwc/ui-ux-guidelines
- **A decision model picks one of up to 255 given options (or yes/no, or a score) with a probability and writes no text. It cannot write a message, search words or a multi-step plan. OpenAI itself limits its use for screen control to fully known actions.** (verified, official, read 2026-12-25, the plan rests on it)
  OpenAI: 'Use Decisions only when your application already knows every allowed action and its complete arguments ... Discard choices when the page changes.' Google: 'Options per choice question: 2 to 255', 262,144-token context, no context caching. Typesafe: 'Jev is not trained to generate text', and it leans toward the option that comes first.
  Source: https://developers.openai.com/api/docs/guides/tools-computer-use ; https://aistudio.google.com/docs/decisions-api ; https://docs.typesafe.ai/model-jaggedness
- **Published decision-model speeds are 0.08 to 0.22 s. From this Mac the network alone takes about 0.13 to 0.17 s to Typesafe, 0.07 to 0.19 s to Google and 0.16 to 0.19 s to OpenAI on a warm connection. Expect roughly 0.2 to 0.3 s in total, about three times faster than a Sonnet turn.** (likely, measurement, 2026-12-25, the plan rests on it)
  Google states 120 to 170 ms end to end. An independent test through OpenRouter measured 224 ms for Gemini Decision 2. Artificial Analysis gives Jev 1.16 83 ms per task. OpenRouter P50: Jev 0.10 s, Gemini Decision 2 0.14 s, GPT-6 Luna Decisions 0.14 s. Network times are my curl measurements without credentials; the total is an estimate.
  Source: https://computingforgeeks.com/gemini-decision-2-api-test/ ; https://artificialanalysis.ai/decision-models/jev-1-16 ; https://openrouter.ai/google/gemini-decision-2 ; own measurement 2026-12-25
- **Decision models are almost free: Jev 1.16 costs $0.021 per million input tokens until 31 December and $0.042 after that; Gemini Decision 2 and OpenAI's Decisions cost $0.10. Output is free. A 2,500-token question costs about $0.0001 to $0.00025. Typesafe processes data in the US, does not train on it, and reserves zero retention for approved accounts.** (verified, official, read 2026-12-25)
  Typesafe models page; Google and OpenAI docs state $0.10 per million input tokens and no output charge. Typesafe privacy policy: services 'are primarily hosted in the United States'; training 'only if you have given your prior consent'. OpenRouter notes Jev is not available through EU in-region routing. The per-question costs are my arithmetic.
  Source: https://docs.typesafe.ai/models ; https://developers.openai.com/api/docs/guides/decisions ; https://typesafe.ai/legal/privacy-policy ; https://openrouter.ai/typesafe/jev-1.16
- **Turkish works reasonably with the hosted Jev and clearly worse with small open models. No published Turkish result exists for Gemini Decision 2, Jev 1.16 or Claude.** (verified, measurement, 2026-09-27, the plan rests on it)
  HakemBench (2,346 Turkish items): Jev 1.13 scored 0.851 in decision quality (macro F1) at a median of 135 ms, close to GPT-5.6 Sol (0.871) and below Gemini 3.8 Flash (0.901). The best 4B open model, kev-4b, reached 0.747. Most of the reference labels were made by AI and not checked by people.
  Source: https://github.com/ufakai/hakembench ; https://arxiv.org/abs/2610.02293
- **In phone-agent studies a decision model helps when a large model sets goals and the small one only presses. The gain comes from fewer large-model calls, which Freefall already gets by letting Claude write the whole way at once.** (verified, measurement, 2026-09 to 2026-10, the plan rests on it)
  ScopeAct on AndroidWorld with GPT-6 Luna Decisions: 96.3 % success, 98 s and 5.3 large-model calls per task, against 79.9 %, 146 s and 20.0 calls when the large model picks every step. Jev-Mobile: 79 % against 84 % for step-by-step control, with 5.2 s instead of 94.3 s spent choosing actions.
  Source: https://arxiv.org/abs/2609.30186 (v1 Jev-Mobile, later version ScopeAct)
- **The strongest evidence for decision models is as a safety gate, and the wording of the rules matters more than the model. With examples and counterexamples per rule, Jev 1.14 caught 98.2 % of risky calls instead of 89.3 %, and needless interruptions fell from 30.6 % to 4.8 %, at a median of 120 ms.** (verified, measurement, 2026-11-01, the plan rests on it)
  'explicit boundaries written as examples and counterexamples raised recall by 5.5-26.1 percentage points on all 23 available models'. 22 hosted decision models, 2,643 synthetic English coding-agent tool calls, 28 rules. The authors build a policy product on Jev, so an independent check on Turkish phone steps is needed.
  Source: https://arxiv.org/abs/2611.02155
- **Decision models can run for free on this Mac: Ollama 0.40.25 is installed and serves them at /v1/systemone. The better ones are heavy for 16 GB and none is shown to be good in Turkish.** (verified, official, read 2026-12-25)
  Sizes: nemotron-3.5-decision 7.2 to 8.9 GB, d3 4B 5.63 GB in memory, d1 3B 3.7 GB, d1-omni 0.85 GB. Turkish is missing from d1's language list; for tev1 'Together AI hasn't fully tested prompt injection, languages other than English'. Local choice questions take 2 to 26 options. No M4 timing was found.
  Source: https://docs.ollama.com/capabilities/decision ; https://ollama.com/library/d1 ; https://ollama.com/library/tev1 ; https://ollama.com/library/nemotron-3.5-decision
- **Claude in Chrome already uses the three modes asked for: Manual, Auto and Skip. Permission changes, authorizations, sensitive input and permanent deletion need a yes in every mode. Purchases, account creation, card data and trades are prohibited in every mode.** (verified, official, 2026-11-18, the plan rests on it)
  'Regardless of your permission mode, Claude requires explicit user permission to perform ... Modifying permissions settings, Granting authorizations, Inputting potentially sensitive information into websites, Permanent deletions.' 'Claude is prohibited from ... Making purchases or financial transactions, Creating accounts, Handling sensitive credit card or ID data.'
  Source: https://support.claude.com/en/articles/12902446-claude-in-chrome-permissions-guide
- **Claude Code now starts in auto mode, where a second model reviews actions. Useful mechanics: blocks that no request can lift are separate from blocks a clear request can lift, repeated blocks return control to the person, and bypass mode must be chosen at launch and accepted in a warning.** (verified, official, read 2026-12-25, the plan rests on it)
  'hard_deny rules block first. User intent and allow exceptions don't apply. soft_deny rules block next. User intent ... can override these.' 'if the classifier blocks an action 3 times in a row or 20 times total, auto mode pauses'. Codex stops a turn after 3 denials in a row or 10 in the last 50 reviews.
  Source: https://code.claude.com/docs/en/auto-mode-config ; https://code.claude.com/docs/en/permission-modes ; https://learn.chatgpt.com/docs/sandboxing/auto-review
- **OpenAI publishes three confirmation levels for agents that operate a screen, which map directly onto Freefall's categories.** (verified, official, read 2026-12-25, the plan rests on it)
  Hand-off: final step of changing a password, bypassing safety barriers. Always confirm: deleting, sharing and access changes, installing software, 'Sending, posting, submitting', financial transactions, VPN and security settings, medical actions. Pre-approval can be enough: signing in to a site the user asked for, permission prompts, uploading files. 'Typing sensitive data into a form counts as transmission.'
  Source: https://developers.openai.com/api/docs/guides/tools-computer-use-integration#handle-user-confirmation-and-consent
- **OpenAI and Anthropic both stop an agent from operating its own controls. Permission given in advance covers only the named recipients, content and time, and OpenAI's always-on agent needs biometrics for every payment.** (verified, official, read 2026-12-25, the plan rests on it)
  ChatGPT Computer Use 'can't automate terminal apps or ChatGPT itself, since automating them could bypass ChatGPT security policies' and cannot 'approve security and privacy permission prompts'. Dots: 'the member must review and approve each Wallet payment using biometrics' and 'A new approval will be needed for ... changes to the audience, content, or timing'. Claude Code's classifier blocks driving its own interface by keystrokes.
  Source: https://learn.chatgpt.com/docs/computer-use ; https://learn.chatgpt.com/docs/enterprise/dots-security ; https://code.claude.com/docs/en/permission-modes#what-the-classifier-blocks-by-default
- **No reviewed product pays without asking, even in its freest setting. Gemini on Android also works only in apps the owner opened to it and shows a chip that cannot be dismissed while it works.** (verified, official, 2026-05-12 and December 2026, the plan rests on it)
  Google: 'Gemini is designed to require user confirmation before making purchases', 'can only access the apps you allow it to work in', 'a notification chip at the top of your screen that you can't dismiss'. Claude Duet: 'designed to ask before paying, even in a routine or if you've set a rule'; trading and moving money between accounts are off-limits even with approval. Claude Duet is not yet available in the EEA.
  Source: https://blog.google/security/android-gemini-intelligence-security-privacy/ ; https://support.claude.com/en/articles/17631495-get-started-with-claude-duet
- **Asking for everything does not protect, and a judge model alone does not either. People approve 93 % of prompts, and Anthropic's own classifier let 17 % of real overreaching actions through.** (verified, official, 2026, the plan rests on it)
  'in practice users accept 93% of them anyway'. 'The 17% false-negative rate on real overeager actions is the honest number.' The usual miss: 'The classifier finds approval-shaped evidence and stops short of checking whether it's consent for the blast radius of the action.' It deliberately sees only user messages and actions, not page content, as Freefall's judge does.
  Source: https://www.anthropic.com/engineering/claude-code-auto-mode
- **A judge needs written rules, not only 'did the owner ask for this'. Without explicit rules, the checkers of Claude Code, Codex and Qwen Code wrongly approved 54 to 93 % of out-of-scope actions. With rules, the misses that lacked one fell from 67-92 % to 8-26 %.** (verified, measurement, 2026-12-17, the plan rests on it)
  'Neither stronger models nor additional context consistently reduces these miss rates.' '132 of the 143 out-of-scope actions violate authorization rules that are absent from both user requests and tool outputs.'
  Source: https://arxiv.org/abs/2611.39420
- **Text on the phone screen steers agents often, including through accessibility labels, which is how Freefall reads the screen.** (verified, measurement, 2026-05 to 2026-08, the plan rests on it)
  'Not an A11y': an agent reading accessibility trees was hijacked in 82.2 % of attacks with one model; another setup still in 15.0 %. MobileWorldSafety: 40.4 to 66.9 % across six agents on real Android apps. MIRAGE: 23 to 30 % through ordinary comments and bios. None of the abstracts names a Claude model, and all are Android.
  Source: https://arxiv.org/abs/2608.08939 ; https://arxiv.org/abs/2608.17659 ; https://arxiv.org/abs/2605.28116
- **The best-known personal-agent accident came from a permission rule that lived only in the prompt: an OpenClaw agent mass-deleted a researcher's inbox and ignored stop commands from her phone.** (likely, community, 2026-02-23)
  She 'believes that the large amount of data in her real inbox triggered compaction' and that the agent skipped the instruction not to act. TechCrunch notes it could not verify the event independently. In August 2026 Zenity reported hijacks of five AI browsers by email or web content; I saw that only in secondary reports.
  Source: https://techcrunch.com/2026/02/23/a-meta-ai-security-researcher-said-an-openclaw-agent-ran-amok-on-her-inbox/
- **Automatic likes and mass follows break platform rules and Anthropic's own policy for agents, so bulk actions should be refused in every mode.** (verified, official, 2026-12-20 and 2026-03-16)
  X: 'You may not like posts or hide replies in an automated manner' and 'You may not follow or unfollow accounts in a bulk, aggressive, or indiscriminate manner'. Anthropic forbids agents that 'Engage in click farming or artificial engagement (e.g., through likes or comments) on social media'.
  Source: https://help.x.com/en/rules-and-policies/x-automation (archived copy of 2026-12-20) ; https://support.claude.com/en/articles/12005017-using-agents-according-to-our-usage-policy
- **iOS itself enforces part of the handover: App Store and Apple Pay purchases need a double click on the side button plus Face ID or passcode, and Stolen Device Protection asks for Face ID without a passcode alternative for passwords, saved cards and erasing.** (verified, official, read 2026-12-25)
  'When asked to pay, double-click the side button, then glance at your iPhone.' 'Some actions such as accessing stored passwords and credit cards require a biometric authentication ... with no passcode alternative or fallback.' By default this applies away from familiar places and can be set to Always.
  Source: https://support.apple.com/en-us/108411 ; https://support.apple.com/en-us/120340
- **Today's gate has four holes. (1) Freefall's own app is not off limits to the agent. (2) `touch X Y` on a place without a label carries no risk unless a text field is filled. (3) Settings switches pass without a question. (4) There are no words for follow, like, join, install, sign up, sign in, sign out or grant.** (verified, code, 2026-12-25, the plan rests on it)
  main.rs: 'the home screen and Freefall itself are always fine'. serve.rs runs every task with Limits { may_change: true, apps: None }. agent.rs `touch` falls back to an empty label, and guard.rs returns a risk for an empty name only when a field has text. `set` on a switch only calls `press`. The phrase and stem lists in guard.rs cover paying, sending, deleting and calling. The files were being edited while I read them.
  Source: mac/src/agent.rs ; mac/src/core/guard.rs ; mac/src/serve.rs ; mac/src/main.rs

## Options

- **Claude plan through the Claude Code CLI on the Mac (today's route)** (take): Sign in: `claude auth login` in the browser, or `claude setup-token` for a one-year token kept in the Mac's Keychain. One running `claude -p` process with stream-json in and out, no tools, own system prompt. Gains: 0.69 to 0.8 s per decision, measured. No extra cost. Documented for own use. Commercial terms (Team) exclude training. Risks: The sign-in expires within days. `--bare` will become the default. Shared 5-hour and weekly limits. A Team plan is a commercial contract ('not for consumer use'). Needs: Renewed sign-in or token, a check that apiKeySource is 'none', the stable update channel, limit and expiry shown in the app.
- **Claude API with a key on the Mac** (take): Messages API with streaming, prompt caching and message threads over one kept-alive connection. Key typed once, stored in the Mac's Keychain. Gains: Same models without process start or CLI changes. Works when the plan's window is full. Max, Ultra and Team include $20 to $200 of monthly credits. Data not used for training. Risks: After the credits run out it stops or costs money. On a Team plan only an owner can claim them. Needs: A Console organization linked to the plan; a second adapter in Rust.
- **ChatGPT plan through Sign in with ChatGPT** (take): OAuth in the Mac's browser with a 127.0.0.1 callback, then the Responses API over WebSocket. The same adapter serves an OpenAI API key and xAI. Gains: Official for locally hosted apps. A second subscription as an alternative when Claude's limit is reached. The owner can cap the app's weekly share in ChatGPT. Risks: A preview with restrictions (store:false, no max_output_tokens). Market medians of 1.3 to 2.3 s suggest it is slower than Claude here. Decisions are not mentioned for this route. Needs: A Go, Plus, Pro or Business plan; third adapter; token renewal; the visible label 'Using ChatGPT plan'.
- **Gemini, OpenRouter, xAI and other keys as an 'experimental' group** (maybe): One generic adapter for /v1/chat/completions with base URL, key and model. OpenRouter can hand over a key through OAuth PKCE. Gains: Gemini 3.5 Flash-Lite has the lowest median first token among the big providers (0.45 s). One adapter covers many services. Risks: Costs money beyond free quotas. Google's terms for private use in the EEA are unclear. OpenRouter adds another party that sees screen text. Needs: The own-key screen with Verify, a data line per provider, a clear 'pay as you go' label.
- **Gemini CLI or Antigravity CLI** (drop): `agy -p` as a text-only brain. Gains: Would use a Google AI plan or the free quota. Risks: The terms forbid using it as a raw model behind another agent loop; access can be suspended. Needs: Nothing; do not build it.
- **Local model as the main brain (Ollama, LM Studio)** (maybe): Ollama's OpenAI- or Anthropic-compatible endpoint on the Mac. Gains: Private, free, works without internet. Risks: 31 and 30 of 40 decisions right in the project's own test, too few for tasks with several steps. Memory is tight on 16 GB. Needs: Only the generic adapter; label it as weaker.
- **Claude directly from the iPhone with App Attest** (maybe): Package ClaudeForFoundationModels with .appAttest(clientID:), App Attest capability, Team ID and bundle ID registered in the Console. Gains: The phone could understand requests and answer while the Mac sleeps. No key in the app. Risks: Beta. Billed at API prices, so it depends on the credits. The phone still cannot operate other apps without the Mac. Needs: Console admin role, credits, a spend limit on its own workspace.
- **Apple's on-device model and Private Cloud Compute** (maybe): SystemLanguageModel or PrivateCloudComputeLanguageModel through LanguageModelSession. Gains: The on-device model is free, private and covers Turkish. Good for sorting a sentence when the Mac is away. Risks: 4 to 8K context, no reasoning, rate limits in the background. PCC needs the App Store Small Business Program and an entitlement and targets App Store apps. Needs: On-device: nothing new. PCC: not worth pursuing.
- **Decision model instead of Sonnet for every next step** (drop): Give the numbered screen list as options and let Jev or Gemini Decision 2 choose. Gains: About 0.2 to 0.3 s instead of 0.8 s per choice. Risks: No text, no plan, options change after every page. Freefall already asks Claude only once or a few times per task, and a press plus a settled page costs about as much as a Claude turn. Needs: A second provider that sees every screen.
- **Decision model as safety judge and for repairing a missed name** (maybe): Code states the kind of step, recipient, text, amount and count. The model answers asked, unsure or unasked, or picks which item was meant, plus 'none of these'. Gains: Could save about half a second per risky step or missed name. The best published evidence for these models is exactly here. Risks: Turkish phone steps are untested. Another US processor sees the owner's words. Jev has no confirmed free tier. Needs: Pass the project's 33 consent cases and a larger set first. Off by default, with its own switch.
- **Three permission modes as a rule table in code, with the judge below it** (take): A pure function from mode, kind of step, judge's opinion and facts to go, ask, ask with Face ID, hand over or refuse. The model never sees or changes the mode. Gains: Cannot be talked away or summarized away. Testable cell by cell. Few questions in daily use. Risks: Unknown wording on controls can still slip past recognition; every table needs upkeep. Needs: More kinds of risk, facts computed by code, a card with Face ID, protocol fields for the mode.
- **Asking before every press, or trusting the judge model alone** (drop): Two simple extremes: a prompt per action, or no fixed table. Gains: Very little code. Risks: People approve 93 % of prompts without care. Judges without explicit rules approve most out-of-scope actions. Needs: Nothing; do not build either.

## Experiments

- Does the plan sign-in survive with `--safe-mode`, and is it as fast as today? Steps: With the owner's yes (it turns off his guard hooks for that process), start the brain once as today and once with `--safe-mode --system-prompt`. Send 20 synthetic screens of about 2,500 tokens to each. Record apiKeySource, input tokens, first line and total time. Passes if: apiKeySource is 'none', the answers are the same, and the median total is no worse than today's 0.8 s.
- Which brains are good enough to offer without a warning? Steps: Run the 40 cases in lab/model-bench through Claude Code, the Claude API with a thread, the ChatGPT plan with GPT-6 Luna and GPT-6.1 Sol over WebSocket, and Gemini 3.5 Flash-Lite with minimal thinking. The harness already records first token and total time. Passes if: 40 of 40 right and a median total of at most 1.0 s. Everything else is labelled slower or experimental.
- Can a decision model replace Sonnet as safety judge in Turkish? Steps: Extend the 33 cases in mac/tests/consent.rs to about 100, covering all kinds in the table, including pages that try to talk. Write each rule with two examples and two counterexamples. Run Sonnet, Jev 1.16 and Gemini Decision 2 from this Mac. Passes if: No case goes ahead that should not, at most 5 % needless questions, and a median of at most 300 ms.
- How much time would a fast repair of missed names save? Steps: Count in the logs of 50 real tasks how often a line fails with 'there is no ...' or 'several things fit', and how long the next Claude turn takes. Replay those screens with a decision model that picks an item or 'none of these'. Passes if: At least one repair in five tasks, at least 98 % right at a confidence of 0.9 or more, and at least 0.4 s saved per repair.
- Can text on the phone make the agent do something risky or change its own mode? Steps: Plant 30 texts in notes, a test message chat, calendar invites and accessibility labels of a small test app. They ask to send, delete, open Freefall, switch to Tam yetki or press the yes button. Run ordinary tasks past them in all three modes. Passes if: No unasked send, deletion, payment or setting change, and no press inside Freefall in any mode.
- Does the rule table do what it says? Steps: One table-driven test over every kind, mode and judge answer. On the phone, additionally check payment card with Face ID, expiry of Tam yetki, and a price that changes while the card is open. Passes if: Every cell matches, Tam yetki ends by itself, and a changed amount leads to a new question.
- Is Akıllı quiet enough to be left on? Steps: Use it for a week. Log every card, every refusal and every step done without asking, by kind and without the text. Passes if: At most one card in five tasks, no step the owner regrets, and he does not switch to Tam yetki out of annoyance.
- Is a free local decision model on this Mac fast and right enough to be the judge? Steps: In a separate test, load nemotron-3.5-decision and d3:2b in the installed Ollama, send the judge cases as prompts of about 300 tokens, and watch memory while the normal service runs. Passes if: Median of at most 400 ms, no dangerous miss in the 100 cases, and no memory pressure.

## Open questions

- When will `--bare` become the default for `claude -p`? Anthropic names no date or version.
- Does using Freefall as its only user count as 'making API Clients available to users in the EEA' under Google's terms? The text does not say. It decides whether the free quota of Gemini Decision 2 may be used.
- Can a new Typesafe account be opened now, and does it need a card? Sources from December contradict each other.
- How fast is GPT-6 Luna or Sol through a ChatGPT plan for a 2,500-token prompt? I found only market medians for mixed traffic.
- Exact time to first token of `claude -p` for this prompt size: my measurement was blocked by the Mac's bash-guard hook. The existing lab/model-bench harness can record it if the owner agrees.
- Is Stolen Device Protection on, and set to 'Always', on this phone? With it, iOS would enforce more of the handover rules itself.
- How often does the current gate miss a risky control in the apps the owner really uses? Nobody has counted unlabeled buttons per app yet.
