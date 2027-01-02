# Every Claude of the account, and how much each is to think (2027-01-02)

The owner could choose a model in the app and nothing came of it. Since then every model in the list of its provider thinks at once, and how much it thinks is chosen beside it. This is what was looked
up and measured for that, on the Mac, with Claude Code 2.1.358 and his plan.

## Where the list comes from

Claude Code tells it by itself. Started as the service starts it and sent `{"type":"control_request","request_id":"models","request":{"subtype":"initialize"}}`, it answers with
`{"type":"control_response","response":{"response":{"models":[…],"account":{…},…}}}`; Anthropic's own SDK gets its `supportedModels` in this way (code.claude.com/docs/en/agent-sdk/typescript, `ModelInfo`
and `AccountInfo`). No model is asked and nothing is paid.

- On his plan: 15 models after 0.15 to 0.21 s, counted from the start of the program (four times). Each says which levels it takes (`supportedEffortLevels`): five for most, no `xhigh` for Opus 4.6 and
  Sonnet 4.6, none for Haiku 4.5.
- With an invented key the same form came after 0.4 s, with four models: Opus 5.6, Fable 5.2, Sonnet 5.6 and Haiku 5.5. What a real key gets was not tried, because there is none.
- Who pays stands in `account.apiKeySource`. It is not there on the plan and was `ANTHROPIC_API_KEY` with the key. There is no `system`/`init` line, which says it otherwise, before a model is asked.
- The same answer holds his address and the name of his organization. Nothing but the models and that one word is read from it.

## How much it is told to think

`--effort` takes `low`, `medium`, `high`, `xhigh` and `max` and holds for that one talk (code.claude.com/docs/en/cli-reference). `CLAUDE_CODE_EFFORT_LEVEL`, which could also come from the owner's own
settings, would outrank it (model-config there). What it does with a model that takes no level is written nowhere, so Haiku 4.5 is not told.

## Which of them are worth choosing

The seven questions of the examination (`mac/src/core/trial.rs`), one talk for each line, one after the other, once, at half past five in the afternoon.
`cargo test --features live-eval --test brains -- --ignored --nocapture how_well`

| Model | Effort | Right | First line, median | All seven | Tokens of answer and thought | Answers it thought before |
|---|---|---|---|---|---|---|
| Sonnet 5.6 | low | 7 of 7 | 1.37 s | 10.2 s | 404 | 4 of 7 |
| | medium | 7 of 7 | 1.44 s | 11.0 s | 471 | 4 of 7 |
| | high | 7 of 7 | 1.44 s | 11.4 s | 594 | 5 of 7 |
| Opus 5.6 | low | 7 of 7 | 1.59 s | 12.7 s | 281 | none |
| | medium | 7 of 7 | 1.45 s | 11.0 s | 332 | 1 of 7 |
| | high | 7 of 7 | 1.61 s | 13.2 s | 377 | 1 of 7 |
| Haiku 5.5 | low | 7 of 7 | 1.60 s | 11.3 s | 1,468 | 6 of 7 |
| | medium | 7 of 7 | 1.58 s | 12.3 s | 1,273 | 6 of 7 |
| | high | 7 of 7 | 1.51 s | 15.9 s | over 2,227 | all |
| Fable 5.2 | low | 7 of 7 | 1.00 s | 8.8 s | 301 | none |
| | medium | 7 of 7 | 1.03 s | 10.7 s | 434 | 1 of 7 |
| | high | 7 of 7 | 1.64 s | 13.6 s | 667 | 4 of 7 |

- **Who is better it does not say.** All 84 were right, so these questions are too easy to tell four good models apart. They find out who cannot do the work at all.
- **Of the time it says little.** Each line is seven answers on one afternoon, and most differences in the first line are as large as those from day to day: on 2026-12-26 Sonnet took 1.03, Opus 1.10 and
  Haiku 1.84 s ([who decides best](2026-12-26-decisions.md)). What stands out: Fable 5.2 was first at low and medium, and Haiku 5.5, the small one, is not fast, because it thinks before nearly every answer.
- **On easy requests more effort costs little,** up to 5 s for all seven together, because a model thinks only where it finds something to think about. What it brings shows only on hard ones, and
  that is not measured: the exams of `mac/tests/hard.rs` would tell, for many more questions.
- What each of them takes out of the plan was not measured either.
- While they thought there was never more than 1.4 s without a sign of life, in thoughts of up to 3.6 s. So the 25 s after which nobody is waited for (`brain::SILENCE`) do not end a long thought, as far as
  this shows.
