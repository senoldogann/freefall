# Claude looks something up, asked directly (2026-12-28)

For the agent inside the app (2026-12-28-agent-in-the-app.md, "searches"): `Direct::look_up` in `mac/src/brain/direct/search.rs`, used by the `Searcher` of
`mac/src/web.rs`. The Mac's own way through Claude Code is as it was, its instructions to the letter. No real server was asked for any of this.

## What the documentation says

Pages on platform.claude.com/docs/en, read on 2026-12-28.

- **The tool** (`agents-and-tools/tool-use/web-search-tool`). Sonnet 5.6 takes all three versions; the newest is `web_search_20260318`. From `20260209` on Claude
  searches out of programs that it writes and runs on the server. `allowed_callers: ["direct"]` switches that off.
- **How often.** `max_uses` caps the searches of a turn, and one that failed counts, too. One too many gives the error `max_uses_exceeded` inside a good answer.
- **Errors** of the tool come in an answer with status 200, as an object in place of the list of results. An empty list means that nothing was found.
- **A pause** (`stop_reason: pause_turn`) comes after ten rounds on the server (`build-with-claude/handling-stop-reasons`).
- **Price** (`about-claude/pricing`): $10 for a thousand searches, none for one that failed, and what it brings as input tokens. After a search Claude begins a new
  round with everything before it, which is paid for again (Google's page on the same tool, docs.cloud.google.com, "additional sampling calls").
- **Sources.** "When displaying API outputs directly to end users, citations must be included to the original source." Whoever changes the answer first is told to
  ask his lawyer how to show them. The service terms of Anthropic (anthropic.com/legal/service-specific-terms, effective 2026-08-31) say nothing about searches.

## Decided

1. **The newest version, called directly.** Programs on the server would be a second tool, one more round, and what is looked up would be kept there under other
   rules (`manage-claude/api-and-data-retention`).
2. **One search for a question.** None of 40 questions needed a second one (2026-12-26-web.md, measured with the search tool of Claude Code, not with this one). The
   agent that asked can still ask otherwise, which is a new question with a hold of its own.
3. **What goes out**: the instructions, the day and the time, and the question as the agent wrote it. The day and the time are the phone's own, so they give away
   roughly its time zone. No `user_location`.
4. **Only what Claude says after a search that worked is told.** If it failed, or if Claude did not search at all, there is no answer: what he remembers would be told as
   if it had been looked up. Sonnet 5.6 cannot be made to use a tool (`models/sonnet-5-6/migration-guide`), only told to.
5. **An answer that breaks off is not asked for again**, unlike on the Mac: there it costs nothing and mends a program that has waited too long.
6. **Held before**: three rounds, the third for a second search that is wanted and refused. Each reads all that was before it and may write 2,000 tokens, because
   `max_tokens` holds for each round and not for the question (`api/messages/create`). With 12,500 tokens for what the search brings, read twice, and the search itself
   that is about $0.17 on Sonnet 5.6. The examples of the two pages have 6,039 and 10,682 tokens for a whole question; no page names a limit, so 12,500 is a guess.
   More than three rounds, up to ten, would need Claude to go on asking for searches that are refused. Afterwards `usage` counts. The second example would cost $0.036.
7. **The addresses** go along as `Found.sources` and end in `agent::Report.sources`: title and address of each page that was cited, each once, and only `http` and
   `https`. An answer that is told as it was found brings only its own; one that Claude puts together brings all he has read for the request. The titles are words of strangers.

## What would have to change for the app to use it

- `here.rs`: a channel in `Task.web` with somebody behind it who holds a `Searcher`, as in `serve/work.rs`, and the pages of the report in the message to the app.
- `agent.rs`, `not_here`: the line about `Action::Web`, but only where there is somebody who searches.
- The message to the app (`ToApp::Answer`) has no place for the pages yet.
- Searching ahead beside the thought, as the Mac does, would cost about $0.04 each time that nobody takes the answer. Nothing here does it by itself.

## To be looked at with the first real search

- How many tokens it brings: `fresh`, `to_cache` and `from_cache` in the log line with `searches=1`. More than 35,000 in all may mean that more is counted than was held.
- Whether Claude cites although his answer is one short sentence. If he does not, `sources=0` stands in the line "looked up on the internet".
- Whether one search is enough, and how long it takes. On the Mac it is 4 s.
