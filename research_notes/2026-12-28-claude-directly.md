# Claude asked directly (2026-12-28)

For the agent inside the app (2026-12-28-agent-in-the-app.md): the app cannot start the program `claude`, so `mac/src/brain/direct.rs` asks over HTTP with a key,
behind the cargo feature `direct`. Whether there will be a key is the owner's to say and not decided. No real server was asked for any of this.

## What the documentation says

All pages are on platform.claude.com/docs/en and were read on 2026-12-28.

- **The talk may only grow.** A block of thinking is tied to everything before it. Sonnet 5.6 and Opus 5.6 answer with 400 if an earlier message, the instructions
  or the tools have changed (`build-with-claude/preserved-thinking/prefix-checks`). So old pictures stay in the talk, where the chat with other providers takes
  them out.
- **Answers go back to the letter**, with blocks of thinking whose text is empty, because the sealed form holds the thought
  (`preserved-thinking/change-tools-or-instructions`). The library keeps fields that it does not know; a test holds it to that.
- **An answer that was broken off.** Half a block of thinking cannot be given back (`build-with-claude/streaming`, Error recovery). The oldest blocks, the newest
  or all of them may be left out, none in between (`change-tools-or-instructions`, Leave out thinking). So the text that came goes back as Claude's own turn,
  without the thought. A turn of plain text from somebody else is allowed at the end and leaves earlier thinking valid (`preserved-thinking`, A turn from another
  provider's model). That it holds in the same way for a half answer of Claude's own is concluded from these two and is said nowhere.
- **If nothing had come yet**, two questions stand in a row. The server joins them (`api/messages/create`).
- **How much was thought** is told at the end of an answer only; until then its thought streams without words or a number (`build-with-claude/streaming`).
- **An empty text** in an answer must not be sent back (said in the library's source, `types/messages/mod.rs`).
- **Cache.** One mark behind the instructions, and one field for the whole request, with which the server marks the end of the talk each time. It looks back 20
  blocks for what was written before; a thought of ours adds four at most (`build-with-claude/prompt-caching`). It lasts five minutes from the last use. A
  read costs a twentieth of a fresh token on Sonnet 5.6, a write a quarter more (`about-claude/pricing`).
- **Thinking cannot be switched off on Sonnet 5.6**, only made small with `effort: low`, as on the Mac (`models/sonnet-5-6/migration-guide`).
- **Troubles.** 401, 402 `billing_error`, 429 with `retry-after`, 429 with the code `enforced_spend_limit_reached`, 529 (`api/errors`). A limit that somebody set
  for his own account is a 400 that only its sentence tells apart (`api/rate-limits`). A refusal by a safety rule is a 200 with `stop_reason: refusal`; so is an
  answer that does not fit its form, `schema_enforcement_failed` (`build-with-claude/handling-stop-reasons`).

## Decided

1. **Anthropic's own library** (`anthropic` 0.5.0, 2026-12-22, a beta) instead of our own reader: putting the sealed thoughts together again is its work. Read in
   its source before it was used:
   - It writes whole questions and answers into a log of the level TRACE (`telemetry/log.rs`). Every call runs with logging switched off, and a test reads the
     most detailed log there is.
   - It waits as long as the server says before it asks again, without an end, and follows up to ten redirects. Both are switched off; `send` asks again by the
     rules of the chat with other providers.
   - `Client::builder` reads no key and no address from variables of the system, `from_env` does and is not used. A proxy it does take from there, so that is
     switched off, too.
   - It needs Rust 1.94.1. The app and the engine are built with rustup's Rust, which is newer. Homebrew's 1.94.0 builds everything but this feature.
2. **No other Claude in its place after a refusal.** The server offers that (`fallbacks`). It would be a second way that nobody has asked for.
3. **An answer that has begun is heard to its end**, by a task of its own, also when nobody wants the rest. Otherwise nobody would know what it cost, and Claude
   would lose its thought each time, because our agent asks the next question as soon as it has read the line it needs. The agent does not wait for that. A
   question whose answer has not begun is hung up on.
4. **The purse** (`mac/src/brain/purse.rs`): a limit for one request of the owner and one for the day, both given by whoever starts it, shared by everybody who
   thinks about that request. It counts money, in billionths of a dollar and without tax: that is what the owner can agree to, and on Sonnet 5.6 a token of an
   answer costs a hundred times as much as one read from the cache. Before each question the dearest it can become is held: one token for each byte that is new,
   4,784 for a picture, 1,000 for what the server adds, all of the talk written to the cache, and the answer, which is not allowed to be longer than what is left.
   When the answer is over, the cost of the server's own numbers counts. If the line breaks in the middle of an answer, all that was held counts. A question that
   got lost before its answer began counts without an answer, one that was refused or never sent not at all. Because so much is held, a limit below about two of
   the longest answers (16,000 tokens, $0.16 on Sonnet 5.6) ends a request that has cost next to nothing.
5. **The prices** (`mac/src/brain/price.rs`) are one table for the three Claudes that can be chosen, from `about-claude/pricing`. Any other cannot be asked. Haiku
   5.5 costs five times as much for a question of more than 100,000 tokens, those from the cache included, and so does the answer to it.
   An account may be set to work in the USA only, which costs a tenth more (`manage-claude/data-residency`). So every question says `inference_geo: global`, which
   is what an account does if nothing is set; one that forbids it refuses the question. Prices agreed with Anthropic for one customer are not known here.
6. **The log** has only numbers for each question: the bytes that went up, the time until the headers came, the tokens of each kind and the cost. A question that
   got no answer leaves the bytes and the time, too.

## What is not known

To be looked at with the first real questions:

- Whether the real server takes the talk after an answer that was broken off: ask, break off after the first line, ask again; a 400 would say no.
- Whether the cache is hit: `from_cache` in the log is above zero from the second question on.

And beside them:

- Whether `cost` is what the account is charged: the page of the account shows it.
- Whether 1,000 tokens are enough for what the server adds by itself. If not, more is counted than was held.
- How a refused question is billed. Some refusals are (`build-with-claude/refusals-and-fallback`); what the server tells counts.
- How long the way there is on mobile data. The whole talk goes up again with every question, pictures included. The server can keep it
  (`message-threads`, a beta), which was not built.
