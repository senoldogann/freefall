#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/// Where a call takes a `language`, it is that of the app, "tr" or "en", in which the owner reads what comes of it. A request has it in its JSON.

/// Gets one line of JSON for the app (`ToApp` in mac/src/companion.rs), from another thread. It is the caller's until this returns.
typedef void (*freefall_here_tell)(const char *line, void *context);

/// Opens the book in `folder` with the 32 bytes of `key`, copies the key, and answers whether the book could be opened. Call once
/// before the first `freefall_here_begin`. Requests that are being done have the book until the last line of the last one: a call meanwhile
/// answers false and leaves that book as it is. After that a call opens the book again from `folder`. A book that cannot be read stays on disk
/// untouched; until one opens, every request uses no lasting book. A null pointer, a key that is not 32 bytes, or a folder that is
/// no UTF-8 answers false. The key never goes into a request, a log line, an error text or a panic message.
bool freefall_here_open(const char *folder, const uint8_t *key, size_t key_length);

/// Keeps the key with which the agent thinks, for `provider` alone ("claude_key", "openai", "gemini", "openrouter" or "xai"): a request that
/// names another one gets nobody. It is copied, takes the place of the one before, and stays in memory only. False: it is no key that can be
/// sent, or no such provider, and there is none now. A length of 0 takes it back and answers true. A request that is being done
/// keeps the one it began with. It never goes into a request, a log line, an error text or a panic message.
bool freefall_here_key(const char *provider, const uint8_t *key, size_t length);

/// Asks a provider for its models with a key that was typed, which costs nothing and shows whether the key is right. It neither keeps that key nor touches
/// the one that is kept, and may be called while a request is being done. False: there is no such provider here, and `tell` is never called.
/// Otherwise it is called exactly once, from another thread, and `context` is needed until then:
/// {"type":"models","models":["..."]} or {"type":"refused","kind":"status","status":401,"text":"a sentence for the owner"}. `kind` is one of
/// status, wait, limit, no_credit, unreachable, declined; `status` is null for all but the first. Of Claude only the models are named whose price is known.
bool freefall_here_models(const char *provider, const uint8_t *key, size_t length, const char *language, freefall_here_tell tell, void *context);

/// The owner has begun to speak: opens the line to the provider of the kept key, so that the first question does not wait for that. The key is not sent, nor anything
/// of his, and it costs nothing. It returns at once and may be called again and again: a line that is open is used again. False, and nobody is called: there is no
/// key, or nobody can read or write down what was spent.
bool freefall_here_dial(void);

/// Why the provider of the kept key did not answer the last time it was asked for a thought, a judgement or a search. True: `tell` was called exactly once before this
/// returns, with {"kind":"no_credit","status":null} or {"kind":"status","status":401}. `kind` is one of status, wait, limit, no_credit, unreachable. False, and
/// nothing was told: it answered, was not asked yet, or no key is kept. It is over with the next answer, and with another key; the same key kept again changes nothing.
/// It is in memory only. Our own limits (`freefall_here_spent`) are no trouble with the provider.
bool freefall_here_trouble(freefall_here_tell tell, void *context);

/// What thinking has cost today in whole cents, rounded up. An answer that is still coming in counts as much as it may cost. -1: nobody can read
/// that, or the book is not open. It returns at once.
int64_t freefall_here_spent(void);

/// Has the agent do a request inside this app (`Request` in src/lib.rs, as JSON). Up to three are done at once, told apart by their `id`. False: nothing was begun, and `tell` is never
/// called, for instance because three are under way, or one with this id.
/// Otherwise lines come until one of the type done, answer, failed or rests, which is the last one; `context` is needed until then. Each request has a thread and a `context` of its own, and no
/// line of another one ever comes there. After "rests" a job waits
/// for the owner with the card of the last line of the type job, and nothing of it runs: a request with the id of the job and `answer` ({"about":"...","is_given":true}) goes on.
/// Of several requests one has the screen at a time. Who has to wait for it says so with {"type":"working","text":"Telefonu bekliyorum","doing":"waiting"}, and says again what it is at once
/// it goes on. What the lines of the type bridge ask for is done in the order in which they come, whichever request they are from: one chain of hands for all. Their numbers tell them
/// apart within one request only. An order of the same `id` may come from two requests at once: it is done once, and both hear what came of it.
/// What `op` of the lines of the type bridge says is for the tunnel, but not {"op":"fill",...}: that names a part of the vault, and the app sends the tunnel
/// {"op":"type_hidden","field":...,"text":"..."} instead, once he has agreed.
bool freefall_here_begin(const char *request, freefall_here_tell tell, void *context);

/// Has whoever thinks name the moments of a request that is over, for its picture (`Recount` in src/lib.rs, as JSON). Requests that are being done do not mind. False: nobody can be
/// asked, and `tell` is never called. Otherwise it is called exactly once, from another thread, and `context` is needed until then:
/// {"type":"recounted","id":"...","moments":[{"at":4.6,"what":"...","more":""}]}. `moments` is empty where nothing came of it. The next one ends it, and so does the next request that is begun.
bool freefall_here_recount(const char *request, freefall_here_tell tell, void *context);

/// The owner speaks or asks for something else: a recount that is under way ends, and tells its one line with no moments.
void freefall_here_recount_stop(void);

/// What can be done while he still speaks (`Hearing` in src/lib.rs, as JSON). It returns at once, and only decides: `tell` is called exactly once before that, with
/// {"is_known":false,"opens":null,"op":{"op":"read_front",...}}. `op` is for the tunnel, or null. As long as a request has the screen, `opens` and `op` are null; with requests that only
/// think or search it is as without any. An `op` that opens something goes to the hands at once, before anything that a request asks of them after this has returned. False: it was not
/// understood, and nothing was told.
bool freefall_here_ahead(const char *hearing, freefall_here_tell tell, void *context);

/// The jobs that wait for the owner in the open book, for an app that iOS has ended meanwhile. `local_time` is what the clock of the phone shows, "2026-12-29T14:00:00".
/// True: `tell` was called once for each of them before this returns, for what he asked first at the beginning, with a line of the type job that has a card. One that a request is at does not wait.
/// False: none waits.
bool freefall_here_waiting(const char *local_time, const char *language, freefall_here_tell tell, void *context);

/// He does not want this job any more, which waits for him (`freefall_here_waiting`). True: it is out of the book, but what it may have done for good stays known there, and `tell` was called exactly
/// once before this returns, with a line of the type failed that says what was done. False: no such job waits, or the disk refuses, and nothing was told. A request that is at it gets a stop instead
/// (`freefall_here_hear`). It takes no place among the three and waits for nobody.
bool freefall_here_give_up(const char *job, const char *language, freefall_here_tell tell, void *context);

/// What a Mac says about what it has learned: `line` as it came, and the answer for that Mac as it goes back. Two kinds. {"type":"along",...} is a piece of it. It is kept in
/// memory until the last one is there, and then joined with the files in the folder of `freefall_here_open`, sealed like the book. {"type":"let_go"}: he wants
/// everything forgotten, and so all that was ever learned is taken away here, too. True: `tell` was called exactly once before this returns, with the answer.
/// False: it was no such line, and nothing was told. It writes to the disk, so call it from a thread where nobody waits, and one line after the other. Nothing of what was
/// sent goes into a log line.
bool freefall_here_learned(const char *line, freefall_here_tell tell, void *context);

/// What the owner asked on the memory page, also while requests are being done; what they know already they know until they end. `correction` is a `Correction` as JSON ({"do":"forget","id":"fact:12"}), as in
/// `FromApp::Memory`. True: `tell` was called exactly once before this returns, with the new page and what was forgotten. False: it was no such correction, the book is
/// not open, or the disk refused; nothing was told. It writes to the disk, so call it from a thread where nobody waits, and one correction after the other.
bool freefall_here_correct(const char *correction, const char *language, freefall_here_tell tell, void *context);

/// The plans that this phone keeps by itself, in the folder of `freefall_here_open`. `local_time` is what the clock of the phone shows ("2026-12-29T08:05:00"). True: `tell` was
/// called exactly once before this returns, with {"plans":[{"id":1,"task":"...","when":"Her gün 08:00","slots":[...]}],"due":[{"plan":1,"at":"...","until":"..."}],"troubles":[{"plan":1,
/// "at":"...","task":"...","is_uncertain":false}]}. `slots` are the times for iOS to announce: {"kind":"once","date":"2026-12-29","hour":8,"minute":0}, {"kind":"daily","hour":8,"minute":0} or
/// {"kind":"weekly","day":1,...}, where 1 is Monday. What nobody started in its time is written down by this, and is among the troubles for two days. False: the book is not open, or
/// the time is none.
/// One that is due is started with `freefall_here_begin`, with "plan":{"plan":1,"at":"..."} as it stands in `due`. Then `words` do not count. It is begun on the disk before anything is
/// done, so it is never done twice; if it is not due any more, the last line says so.
/// For a run now, give freefall_here_begin "plan":{"id":1,"task":"...","since":"..."} from the row, with a new request id. For a notification include task alongside plan and at.
/// Rows also have kind (once, weekly with days, place with is_every), is_paused, is_running, since, optional next and optional last {at,text,has_worked}. Copy since verbatim.
bool freefall_here_plans(const char *local_time, const char *language, freefall_here_tell tell, void *context);

/// He has arrived at a place for which something is planned, or left it: {"place":"home","edge":"arrive","at":"2026-12-29T17:30:00"}, `edge` "arrive" or "leave", `at` what the clock showed then. From
/// then on such a plan is in `due` of `freefall_here_plans` like one of a time. Such plans have no `slots` there but {"watch":{"place":"home","edge":"arrive"}}. False: the book is not open or the disk
/// refuses: say it again later. Saying it twice does nothing twice.
bool freefall_here_reached(const char *arrival);

/// {"type":"pause_plan","id":1,"task":"...","since":"...","is_paused":true,"local_time":"..."} or type "unplan" without is_paused.
/// False if stale or unavailable. Reload the page and replace alerts and watches, also when the list is empty.
bool freefall_here_change_plan(const char *line);

/// Takes a plan away. False: the disk refuses, and it is still there.
bool freefall_here_unplan(uint32_t plan);

/// What the app has to say to the request with this id, as JSON (`FromApp`). No other one hears it. False: that one is not being done any more, or it was not understood.
bool freefall_here_hear(const char *request, const char *line);
