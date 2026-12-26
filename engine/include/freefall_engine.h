#ifndef FREEFALL_ENGINE_H
#define FREEFALL_ENGINE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef void (*freefall_engine_tell)(const char *line, void *context);

/// Connects to this phone's own RemotePairing daemon over the loopback packet tunnel (10.7.0.1:<port>, 0 = default 49152).
/// Holds the live local Phone session for freefall_engine_exec. Calls tell on error.
bool freefall_engine_connect(const uint8_t *record, size_t length, uint16_t port, freefall_engine_tell tell, void *context);

/// Returns whether a local Phone session is currently open and alive.
bool freefall_engine_is_alive(void);

/// Drops the local Phone session cleanly, releasing remoteAXService.
void freefall_engine_disconnect(void);

/// Executes one BridgeOp JSON asynchronously and invokes on_reply once from a background thread with BridgeReply JSON.
void freefall_engine_exec(const char *op_json, freefall_engine_tell on_reply, void *context);

/// Reaches this phone's own developer services through the tunnel of the app and reports how long each step took.
bool freefall_engine_try(const uint8_t *record, size_t length, uint16_t port, freefall_engine_tell tell, void *context);

#endif
