# Plans without a Mac · 29 December 2026

**At 08:00 iOS can alert. No Freefall process is guaranteed to run.** Offer “Remind me and let me start it” for “Her sabah sekizde …”. The Mac can unlock the phone (`mac/src/serve/work.rs:103–121`). This design uses no passcode or keypad. Sources at `ed6efa0f` and in Xcode's iPhoneOS 27.3 SDK.

## A night without a touch

- **Local notification.** Schedule a [calendar trigger](https://developer.apple.com/documentation/usernotifications/scheduling-a-notification-locally-from-your-app) ahead. iOS delivers without Freefall. Focus may delay visibility. Show only “A plan is waiting”. An authenticated foreground [action](https://developer.apple.com/documentation/usernotifications/handling-notifications-and-notification-related-actions) launches the app after unlock. Register before launch completes (`UNNotificationTrigger.h:41–43`, `UNNotificationAction.h:16–23`).
- **[AlarmKit](https://developer.apple.com/documentation/alarmkit/scheduling-an-alarm-with-alarmkit)** needs permission and can interrupt Focus and silent mode. Reserve it for an actual alarm. Its intents attach to stop and secondary actions, with no scheduled work callback at onset (`AlarmKit.swiftinterface:257–259`).
- **Tunnel.** With “Dışarıda da çalış”, a running provider can compare wall time on wake and maintain its connection. A timer waits through [CPU sleep](https://developer.apple.com/forums/thread/836879). A state post cannot guarantee an app launch (`NEProvider.h:83–93`, `ios/Route/RouteProvider.swift:67–86,130–137`). Keep plans and credentials in the app. [TN3120](https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers) describes networking uses. The tunnel has already died at 50 MB ([measurement](2026-12-26-own-way.md)).
- **[BGTaskScheduler](https://developer.apple.com/documentation/backgroundtasks/bgtaskrequest/earliestbegindate)** sets a lower bound only (`BGTaskRequest.h:28`). [Refresh may never run](https://developer.apple.com/forums/thread/685525). Continued processing extends work already started. Silent push requires a server.

## When the phone is locked

After first unlock, if the app gets execution time, try a harmless local order such as a calculation, then a public exchange rate over HTTPS. Both avoid the screen. A model search needs credentials, consent and budget. The general agent currently requires unlocked hands and an app list. Prepare generic text and sound ahead. Keep private answers and speech for unlock (`ios/Reflex/Sources/Reflex/Order.swift:42–47`, `ios/App/Hands.swift:58–70`, `Assistant.swift:420,962–966,1374`, `Here.swift:91–104`).

For screen work, queue the selected occurrence on tap. Resume as soon as the app is active, protected files are available and the agent and tunnel are ready. Recheck on each event and stop on relock. [Protected data](https://developer.apple.com/documentation/uikit/uiapplication/protecteddatadidbecomeavailablenotification) signals file access. It cannot authenticate anyone or guarantee a wake (`UIApplication.h:161,586–587`, `Assistant.swift:244–276`). Require one fresh lock query before acting. The tunnel listener invalidates cached state during work and disappears at rest (`mac/src/alone.rs:106–110,176–213`). Unlocking into another app alone cannot promise execution.

## One occurrence, one attempt

Keep the sealed list in the engine. Replace `Plans::none()` and pass the task for execution and original words for consent separately (`engine/src/lib.rs:267–299`, `mac/src/here.rs:280–298`, `serve/appointment.rs:77–90`). A tap never approves a sensitive step.

- Give every plan revision a permanent UUID. Key each occurrence by that UUID and scheduled local date and time. Reconcile on launch, time or zone change, tap, connectivity and request completion. Reject cancelled, stale or duplicate actions. A repeating alert opens the current list for selection. Never infer today's authority from yesterday's tap.
- Reuse `mac/src/core/schedule.rs:57–68,107–135,189–204`. Offer an unstarted occurrence only while **less than 30 minutes late**, including after power loss. Queue a selected one behind a request or until the required network returns. Recheck expiry before starting. From 08:30 mark the latest miss once, advance repeats and retire one-offs. Keep reports under two days. Never depend on redelivery after boot.
- Serialize under the book lock. Persist the report owed, then advancement before dispatch (`mac/src/store.rs:221–283`, `serve.rs:682–687`). Use the occurrence ID for both writes, job and result. Require a readable book. After advancement never redispatch. If interrupted, show “outcome unknown” unless receipts prove it. Record intent before irreversible steps (`jobs.rs:319–421`). Failed writes stop work. This can lose a run.

## One touch to move the list

`ios/App/LastSeen.swift:3–13` caches reusable numbers, localized dates and tasks (`Link.swift:136–140`, `mac/src/serve/tell.rs:83`). Missing words, year for one-offs and cursor cannot be reconstructed. Keep it read-only until one final live exchange.

1. Offer “Move all to this phone” on a fresh list between peers advertising plan transfer. Explain the loss of locked execution. Drain active jobs, freeze edits and both Mac schedulers including missed work, then revalidate the list. The switch alone is unsafe. Install resets it and missed work has a separate path (`mac/src/setup.rs:73–74`, `serve/afar.rs:299–303`, `serve/appointment.rs:142–149`).
2. Journal one immutable batch on the Mac, bound to this installation and transfer ID. Send full plans including cursors over the sealed link. Stage under fresh phone IDs, sealed and inactive. After durable acknowledgement remove the batch durably from Mac plans before granting activation. [Leaving](2026-12-29-takes-it-along.md) alone grants nothing.
3. On restart resolve the journal before scheduling. Retry only the same grant to the same installation. Commit activation and receipt together. Retain the receipt after deletion. Lost storage or identity leaves the batch visibly blocked, never reassigned by timeout. In Mac mode pause phone plans and keep them separately labelled.

## Recommendation and cost

Start with new phone plans, [permission](https://developer.apple.com/documentation/usernotifications/asking-permission-to-use-notifications) at first save, a list with Run and Delete, and the authenticated action. Check settings and pending requests on return. Show unscheduled plans if denied or over [64 requests](https://developer.apple.com/forums/thread/811171) across the app. Weekdays cost five repeating slots. Add transfer separately.

Waiting adds no poll, model call or phone query. Battery cost is unmeasured. Compare matched unplugged locked nights with the tunnel on, with and without a scheduled alert. Use `tools/power.sh` at both boundaries. Keep the service stopped between readings (`tools/env.sh:30` restarts it). Compare battery hours and whole-phone mean mW. Reject rebooted intervals (`tools/power.sh:7–16`). Test the first morning request separately before Mac contact.

On the phone, schedule the same calendar trigger before shutdown, offline and during another request. Try at +29 and +30 minutes, double tap, change zone, revoke permission and interrupt each transfer write. Expect one authorized effect at most, none after expiry, one outcome per occurrence and no simultaneous ownership. Count alert delay, tap to effect, phone queries and model calls.

**The trade-off** is interaction and possibly a missed run. Only with permission, try one [Shortcuts “Bildirim” automation](2026-12-25-shortcuts.md) for all plans. Filter on Freefall's generic due alert. Have an App Intent read the due list, never execute notification text. Try two scheduled alerts locked and untouched, then a result alert. Expect two harmless timestamps and no loop. Test again [just after first unlock](2026-12-26-apple.md). Locked execution remains a guess.
