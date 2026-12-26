# Going to iOS 27.3.1, and "Hey ajan" in one breath

Two others (Gemini) looked this up on 2026-12-26, with links. Nothing here was checked a second time or tried on the phone; what they call reported is only that.

## The update (F8, "Now" item 2)

From 27.2 beta 4 (24B5110a) to 27.3.1 (24C101). There is no way back: Apple signs only 27.3 and 27.3.1.

**The greatest risk is our own way in (N1).** The phone pairs with itself through the tunnel (RemotePairing on 10.7.0.1:49152). On 27.3 others report "Connection reset by peer" there, among
them somebody with an iPhone 17 Pro Max on 24C65 (github.com/paulstraw/slashplayed/issues/180, github.com/SideStore/SideStore/issues/1847); another iPhone 17 Pro Max works. Pairing for the
first time through that loop resets on 27.3. The cause is open. From the Mac, RemotePairing works on 27.3.

- So before the update: read both issues again, and see whether a fix or a cause is known. If it breaks, mobile data goes back to what it was before 2026-12-26.
- After 19 January the beta puts a notice over every unlock, which breaks planned work. Warnings from 12 January. Staying is no way out either.
- 27.3 to 27.3.1 changed nothing in the services we use (binary diffs, github.com/ipsw-diffs/ios-27). 27.3 changed remotepairingd, NetworkExtension, Speech and ActivityKit; axauditd and
  AlarmKit are the same.

In this order:

1. Before: the trial that takes the developer image off. Uninstall `com.apple.MobileAsset.DDI` over cryptexd, not by unmounting, which leaves an entry that is in the way afterwards. Write down the times of
   the regression set, F2, F5, F6, F7, N1, V2 and B5 on the beta.
2. Encrypted backup in the Finder, over the cable. It has no `past.json`, `last-seen.json` and nothing of the private network of the app (`Application Support/tailnet`): there one signs in again if the phone
   had to be restored.
3. Beta updates off (Settings, General, Software Update), then 27.3.1 is offered. If not: Finder, Option and "Check for Update", never "Restore".
4. At home, on the cable, the service stopped. Afterwards unlock once.
5. Look at: developer mode, the app opens, VPN, local network, Back Tap.
6. The developer image, phone unlocked, at home: `devicectl` does not reach the phone over Tailscale, so it does not come back while the phone is away. Xcode 27.3 on this Mac has the right one (27C47).
7. The way of the Mac, then our own way in on mobile data, then the regression set, with the build written next to it.

Not known: whether beta 4 goes to 27.3.1 in one step, whether a backup of the beta can be restored on 27.3.1, what Apple promises to keep.

## "Hey ajan, saat kaç" ("Now" item 6)

- Every way of Apple's starts the app after the phrase, and what is said in the same breath is lost: Vocal Shortcuts, "Hey Siri" with a shortcut (its phrases take no free text), Voice Control, Sound Recognition.
- Only a microphone of our own that is always open keeps the whole sentence. iOS allows it (background audio); the orange dot stays on, calls interrupt it, and it may fail to open again in the background.
- Nobody has published what an open microphone costs on an iPhone 15 to 17. All numbers found are guesses.
- To find the phrase: microWakeWord (Apache-2.0, 60 KB, trained with made-up voices) after a voice detector (Silero, MIT). Porcupine has no Turkish and no free use any more.
- First trials, 30 minutes each: ten times "Hey Siri, Freefall dinle" with a dark, locked phone (all ten open the microphone, within 1 s); then mean power with and without an open microphone, 15 minutes each.
  Below 150 mW more and back within 2 s after a call it is worth building.
