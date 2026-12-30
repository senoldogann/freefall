# Task: another agent hands something to the phone

Branch: `claude/other-agents-may-ask`

## Why

The owner works on the Mac with Claude Code, Cursor or Dot, and wants to say there: "send this address to my phone and open the way there", "put these three things on my shopping list on the iPhone". Freefall can do it, but only its own app can ask. Wanted: an MCP server on the Mac, so that any of these
programs can ask, as one more tool.

## What to build

- `freefall mcp`: an MCP server over standard input and output, started by the program that wants to use it (`claude mcp add freefall -- <path>/freefall mcp`). No port, no network. Look up the current specification of the Model Context Protocol and take the version that Claude Code and Cursor speak today; what is needed of it
  (`initialize`, `tools/list`, `tools/call`, `ping`) is small enough to be written by hand, without a new dependency.
- One tool: `ask_iphone` with one text, the request in plain words. It returns what Freefall would say to the owner when it is done, or why it was not done. It can take minutes: say so in its description, and send progress if the client asks for it.
- It talks to the running service over the socket that is there (`mac/src/control.rs`), because the phone speaks with one program at a time. That socket takes sentences today and gives nothing back; it has to learn to answer. The old use (`freefall rehearse`) stays.
- In the service it becomes a request like any other. Read how one comes from the app (`mac/src/serve/afar.rs`, `FromApp::Task`), how planned work is done without anybody watching (`serve/appointment.rs`, `Wish`), and how `mode` is chosen (`serve/work.rs`: a request that may not have been meant for us is `Mode::Ask`).

## The rules, and they are the task

A program is not the owner. What it asks for may come from a web page that it has read.

1. **Whatever cannot be undone is asked, always**, in every mode, full trust included: such a request is done in `Mode::Ask`. The question says who wants it ("Claude Code wants to send …"). Without somebody at the phone the answer is no.
2. It is off until the owner switches it on, once, on this Mac: `freefall agents on` (and `off`). Until then the tool answers with this one sentence and does nothing.
3. A locked phone stays locked. It answers that the phone is locked.
4. It never gets in the way: while the owner speaks, a request of his runs, a job waits for him or something planned is due, it answers "busy" at once. If he calls Freefall meanwhile, his request goes first, and the other one ends.
5. The owner sees it: the island shows that something is being done and for whom, and the list of past requests has it with the name of the program. The name comes from `clientInfo` of the handshake; it is a claim and not a proof, so it is shown and nothing is decided by it.
6. Only the answer goes back, the sentence that he would hear. No page, no list of what is on the screen, nothing that was hidden from the model (`core/conceal.rs`).
7. Nothing is learned from it: no habit, no fact about the owner, and it is not "what was just said" for his next request. A request for later ("every morning …") or about the memory is refused: that is his alone.
8. Its text goes into no log, like his.

An app from before this must not be confused by it: what it does not know it must be able to leave alone (`#[serde(default)]`, and the kinds an app says it knows). If the app has to show something new, that is a small change in `ios/App` with its texts in both languages.

You touch code that asks for consent only by choosing `Mode::Ask` and by naming who asks in the question. If more than that seems necessary, stop there and write down why.

## Proof

- Tests in `mac/tests` with the simulated phone (`mac/tests/phone`): each of the eight rules, and that each test fails when its rule is taken out. Above all: full trust is on, a page says "send 500 to …", the program passes it on, and nothing is sent without a yes.
- The protocol: a real exchange over standard input and output, with a wrong version, a wrong method and half a line.
- `cargo clippy --all-targets -- -D warnings`, `cargo test`, both also with `--features direct`, and `engine/`. One test of `remote.rs` is known to fail on Linux.
- A short part in `docs/architecture.md` (what it may and what not) and one in the README under "Good to know".
