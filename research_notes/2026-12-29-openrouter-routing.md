# Which OpenRouter server answers, and whether we should choose it (2026-12-29)

The phone asks OpenRouter with `provider.sort = "latency"` and one `session_id` for all talks (`mac/src/brain/chat.rs`, only with a purse).
The Mac sends neither. Before giving the Mac the same, it was measured. **No gain: the Mac stays as it is.**

## Measurement

The agent's real first question (system prompt of 14,862 letters and the first page, caught by a made-up server from `hard.rs`), then four
more turns with what the model answered and the page again, as the agent goes on. meta/muse-glimmer-1.5, `reasoning_effort: low`, streamed.
A is what the Mac sends today, B adds the two fields. Four talks of five turns each; A and B took turns, so a slow minute hit both.

| | A, as the Mac | B, as the phone |
|---|---|---|
| first word, median | 0.64 s | 0.74 s |
| first word, mean | 0.80 s | 0.88 s |
| slowest | 1.31 s | 2.00 s |
| later turns, median | 0.63 s | 0.74 s |
| prompt tokens read from the cache after the first turn | 92 % | 90 % |
| servers | Inworld 9, DeepInfra 10, PrimeIntellect 1 | DeepInfra 20 |
| cost of 20 questions | $0.0078 | $0.0083 |

OpenRouter keeps a talk on the server that knows it without being told: the cache was hit as often in A as in B. Sorting by latency chose
DeepInfra every time, which was not the fastest of the six that evening. Twenty questions a side do not tell whether B is worse, only that it
is not better.

## What this does not say

- The 16 s thoughts seen in the exam the same evening (`hard.rs`, after the fix of glued lines) did not come back here; the longest was 2 s.
  Whether they came from a server or from long reasoning is not known: the exam does not log which server answered.
- Other models have other servers. The phone's choice was not measured and stays until somebody does.

## Reproduction

Catch the body: a made-up OpenAI-compatible server on 127.0.0.1 that keeps what it is sent, and the `hard` exam with
`BASE=http://127.0.0.1:<port>/v1 MODEL=meta/muse-glimmer-1.5 EFFORT=low ONLY="film listemi" RUNS=1`. Then the same body to OpenRouter,
streamed, timing the first piece of `content`; after each turn the answer and "<its first line>: ok" with the page go on the talk. A and B
alternate. The key is read from a file and never printed. 40 questions cost $0.016.
