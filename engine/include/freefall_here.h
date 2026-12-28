#pragma once
#include <stdbool.h>

/// Gets one line of JSON for the app (`ToApp` in mac/src/companion.rs), from another thread. It is the caller's until this returns.
typedef void (*freefall_here_tell)(const char *line, void *context);

/// Has the agent do one request inside this app (`Request` in src/lib.rs, as JSON). False: nothing was begun, and `tell` is never called.
/// Otherwise lines come until one of the type done, answer or failed, which is the last one; `context` is needed until then.
bool freefall_here_begin(const char *request, freefall_here_tell tell, void *context);

/// What the app has to say to the request that is being done, as JSON (`FromApp`). False: nobody listens any more, or it was not understood.
bool freefall_here_hear(const char *line);
