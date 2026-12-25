#pragma once
#include <stdbool.h>
#include <stddef.h>

/// A voice that is ready to speak. It may be used from any thread, for one text at a time.
typedef struct FreefallVoice FreefallVoice;

/// Gets 48 000 samples a second, one channel, from -1 to 1. Answers false when it has heard enough.
typedef bool (*FreefallVoiceTake)(const float *samples, size_t count, void *context);

/// Reads what the voice with this name needs from the folder that `tools/voice.sh` made. Null when that is not possible; then
/// `why` is a text for `freefall_voice_forget`.
FreefallVoice *freefall_voice_open(const char *folder, const char *name, size_t cores, char **why);

/// Says a text, calling `take` on this thread for every piece of sound as soon as it is there.
bool freefall_voice_say(const FreefallVoice *voice, const char *text, FreefallVoiceTake take, void *context, char **why);

void freefall_voice_forget(char *reason);
void freefall_voice_close(FreefallVoice *voice);
