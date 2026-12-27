# A call, an alarm or other headphones in the middle of a talk

What somebody who changes this code needs. Documented, observed and guessed stand apart.

## What iOS does

Documented:

- iOS 27 deprecates `interruptionNotification` for `didBecomeActiveNotification`,
  `didBecomeInactiveNotification` (context: `deactivationContextKey`, `source` app/system,
  `interruptionContext?.reason`) and `resumptionRecommendationNotification`, on the main queue.
  Apple: the old model gets out of sync when no end event can be delivered, so a began is not
  guaranteed an ended. https://developer.apple.com/documentation/avfaudio/handling-audio-interruptions
- The reason never names the cause: only default, appWasSuspended, builtInMicMuted,
  routeDisconnected. A call, an alarm, Siri and another app are all default.
- Full-screen call interrupts at ring; banner plus `setPrefersNoInterruptionsFromSystemAlerts(true)`
  only on accept. https://developer.apple.com/documentation/avfaudio/avaudiosession/setprefersnointerruptionsfromsystemalerts(_:)
- 560557684 is cannotInterruptOthers: a non-mixable session activated from the background.
  561145187 cannotStartRecording is starting a mixable recording from the background.
  `AudioRecordingIntent` documents no interruption exemption.
- Route change carries a reason; headphones out, the app should pause itself. Since iOS 17
  `prefersInterruptionOnRouteDisconnect` defaults true, so a disconnect can also arrive as an
  interruption. https://developer.apple.com/documentation/avfaudio/avaudiosession/routechangereason
- Engine configuration change: the engine stops itself and uninitializes; nodes keep old formats.
- Media services reset: recreate audio objects, reset category/options, wait for the owner.

Observed, not contract: on iOS 27 the legacy began still arrives beside the new one; a configuration
change can arrive after interruption ended and stop an engine just restarted; the order of route,
interruption and configuration notifications is undocumented, so handlers re-read reality and are
idempotent; `AVSpeechSynthesizer` does not auto-pause on route loss; a mixable session can
re-activate from the background, and rebuilding an engine on a still-active session without
`setActive(true)` works there, which is what listen-on already does.

Guessed: shouldResume after a declined call and after Siri, withheld when the owner deliberately
starts another app; alarm snooze behaviour; shouldResume for alarms is undocumented.

## The two traps

1. Told late: the system deactivates the session of an app it suspends and tells it only when that runs again. Such a word has no
   `interruptionContext`: the header of iOS 27 (AVAudioSession.h) says that it "is only present when the session was interrupted by another
   application", and that the old reason `appWasSuspended` does not come any more since iOS 16. So only what has this context counts; our own closing has
   none either.
2. AirPods: opening the microphone switches A2DP to HFP by itself (measured: stereo 48 kHz to mono
   24 kHz), which changes route and configuration while the AirPods are still there. Only
   `oldDeviceUnavailable` counts as a device gone, never categoryChange, routeConfigurationChange,
   override, `defaultToSpeaker`, or our own `setCategory`.

## What the app did before, and the rule now

Before: only media-services reset and loudspeaker configuration change were observed. A half-said
request cut by a call ran into `handOver` after the silence timers and was carried out; headphones
out mid-answer replayed the answer on the new route, with defaultToSpeaker possibly the room; the
system voice could wait for a delegate call that never comes, holding the session and the duck.

Now one rule (`Talk` in ios/Reflex), heard in one place (`Assistant.soundTaken`): whatever takes the sound away ends what was going on, and
nothing begins again by itself. Half a request is dropped, and the Mac gets an empty `hearing`, which stops a guess that was not made yet; an
app that was opened early stays open. Listening on after an answer and speaking end, the text stands. A question that waits for his yes, or work, goes on
and only its voice stops. A `say` that waits for the system's voice returns whether iOS calls the delegate or not.

Only a real phone can show: a call in each of these states, AirPods taken out while it speaks (the engine may begin again on the
loudspeaker before the change of route is told), and whether the next press works at the first try.

## Not now

- Headphones that come in while it listens: ending the request on a configuration change would break
  exactly those who wear AirPods; it needs trying on a phone first. The microphone engine has no
  configuration observer and its tap format is captured once.
- Media services reset while speaking: buffers go nowhere, the clock ends it, the session is not
  re-activated until the next listen.
- Music that stays quiet during long jobs and asking: the session keeps duckOthers from mic-open
  until rest; behind another app iOS does not let us change the session, so it is a question for
  the phone.
