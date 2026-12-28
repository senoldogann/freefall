#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/// Gets one line of JSON for the app (`ToApp` in mac/src/companion.rs), from another thread. It is the caller's until this returns.
typedef void (*freefall_here_tell)(const char *line, void *context);

/// Opens the book in `folder` with the 32 bytes of `key`, copies the key, and answers whether the book could be opened. Call once
/// before the first `freefall_here_begin`. A running request holds the book until its last line: a call meanwhile answers false and
/// leaves that book as it is. Between requests a call opens the book again from `folder`. A book that cannot be read stays on disk
/// untouched; until one opens, every request uses no lasting book. A null pointer, a key that is not 32 bytes, or a folder that is
/// no UTF-8 answers false. The key never goes into a request, a log line, an error text or a panic message.
bool freefall_here_open(const char *folder, const uint8_t *key, size_t key_length);

/// Has the agent do one request inside this app (`Request` in src/lib.rs, as JSON). False: nothing was begun, and `tell` is never called.
/// Otherwise lines come until one of the type done, answer or failed, which is the last one; `context` is needed until then.
bool freefall_here_begin(const char *request, freefall_here_tell tell, void *context);

/// What the app has to say to the request that is being done, as JSON (`FromApp`). False: nobody listens any more, or it was not understood.
bool freefall_here_hear(const char *line);
