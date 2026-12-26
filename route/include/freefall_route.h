#ifndef FREEFALL_ROUTE_H
#define FREEFALL_ROUTE_H

#include <stddef.h>
#include <stdint.h>

typedef void (*freefall_route_tell)(const char *line, void *context);

/// Asks whoever holds the way into the phone for one thing, as JSON (`Wish` in src/lib.rs). They are done one after the other, and
/// `tell` is called exactly once for each, from another thread, with the answer as JSON (`Answer`). `record` is read before this
/// returns and needed only to open a way.
void freefall_route_ask(const char *wish, const uint8_t *record, size_t length, freefall_route_tell tell, void *context);

#endif
