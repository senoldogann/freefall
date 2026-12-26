#ifndef FREEFALL_TAILNET_H
#define FREEFALL_TAILNET_H

#include <stddef.h>

typedef void (*tailnet_packet)(const void *packet, size_t length, void *context);
typedef void (*tailnet_told)(const char *line, void *context);

/// See ../main.go. Both callbacks come from any thread, for as long as the process lives.
void tailnet_start(char *dir, char *hostname, tailnet_packet in, tailnet_told tell, void *context);
void tailnet_out(void *packet, size_t length);
void tailnet_moved(char *name);
void tailnet_login(void);
/// Writes how much of the memory is Go's as text into the `length` bytes at `text`.
void tailnet_memory(char *text, size_t length);

#endif
