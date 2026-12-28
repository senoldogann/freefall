# No computer at all: what is new (2026-12-28)

Adds to `2026-12-27-without-a-computer.md`. Read on GitHub and the web on 2026-12-28; nothing of it tried by us yet.

## The way in without a computer is walked by others now

- **Pairing.** iOS 27 lists under Settings, Privacy & Security, Developer Mode every host nearby that offers itself over Bonjour as `_remotepairing-pairable-host._tcp`
  ("Pair with ..."). An app on the same phone can be that host: a tap, the passcode and a six-digit code, and both sides keep each other's keys
  (github.com/barismd/BariStore, `docs/pairing.md`; StikDebug since 3.2.0; Mobile Dive, `iOS/App/SelfPair.swift`, Apache-2.0). Offered once a second, the entry appears
  within a second of the page being opened; offered every 5 s it did not. The host has to stay awake meanwhile: siboot keeps itself awake with Picture in Picture.
- **Developer Mode on a phone that never saw a computer.** The one open question that could have ended everything. The maker of siboot writes that the switch appears while
  a host waits to pair, and that the case "never paired with a computer" was mended by pairing first and looking for the service only afterwards, because port 49152 does not
  answer as the pairing service before (github.com/FrizzleM/siboot/issues/6, 2026-12-05). Somebody restored it that way without a computer on an iPhone 17 Pro with 27.2.1
  (issue 1, 2026-11-22). Against it: a report from 27.0.0 where it went away again and Settings timed out (issue 6, 2026-12-24), and Mobile Dive still calls a never paired phone
  unverified. So: likely, not proved, and it may need closing Settings and opening it again.
- **After pairing** the way leads through a loopback VPN to `10.7.0.1`, as ours does. It opens on Wi-Fi or without any network, not on mobile data alone.
- iOS 27.3, 27.3.1 and 27.4 beta appear among the phones of those who got as far as signing in, so nothing found says that they closed this door.

## Getting the app onto the phone

| Way | State on 2026-12-28 | For Freefall |
|---|---|---|
| TestFlight | Mobile Dive is there openly, with new public builds in December (build 43 and later) | The way for others; the review is still a question to Apple |
| Signed on the phone itself (siboot in a-Shell, SideInstaller) | Works without a computer from iOS 27; a free account signs for 7 days, a paid team for a year. Since about 2026-12-20 Apple refuses many of these sign-ins (-29004) | For the owner's own team possible; a tunnel extension needs a paid team. Asks for the password of the Apple account in somebody else's program, so only as a last resort |
| A loopback app from the App Store | LocalDevVPN was taken down in December 2026 | Shows the risk: whatever is only that does not stay. Freefall brings its own tunnel |

## Thinking without the Mac

- "Ask Claude" of the Claude app runs without opening the app and counts toward the plan (support.claude.com, article 10263469). Whether another app gets the text back is
  written nowhere: to be tried on the phone, with a shortcut in between.
- Mobile Dive runs a model of 4B (Sico-GUI, 2.6 GB) on the Neural Engine of an iPhone 17 Pro: about 1 s for a named button, 2 to 4 s otherwise, lost in long tasks. Good for
  what is simple when nobody else can think, no replacement.
- The sign-in of the Claude plan is not copied into the app; that has not changed.

## What follows

The first step can be built and tried on the owner's own phone: Freefall offers itself as a host, the phone pairs with it, and the tunnel goes in with that pairing instead of
the one the Mac brought. Then the developer image is fetched by the app. A phone that never saw a computer is needed only for the last proof.

## What lasts, and what the store took down (evening of 2026-12-28)

Read again at the source unless it says otherwise.

| What | A restart | An update of iOS | A changed passcode |
|---|---|---|---|
| The pairing of the phone with itself | Nobody writes that it is lost; the guides only name the image as what comes back. Not tried by us | "may expire" (SideStore's help, not read again) | Lost: "resetting or changing your device's passcode will invalidate its pairing file" (StikDebug, PAIRING.md) |
| Apple's image for developers | Stays since iOS 26.4: "now the DDI only unmounts after an update/reset, no more reboots" (StikDebug 3.1.11, 23 September) | Gone, to be fetched again | Unknown |

- LocalDevVPN and Swipterm were removed from the App Store at the same time in December (Swipterm's own page). Its page gives no reason. One report names the guidelines 2.5.1,
  2.5.2 and 4.3; its page could not be opened, so that is not checked.
- StikDebug left the helper apps for a tunnel twice in December (3.3.0 and 3.4.0): whoever leans on the tunnel of somebody else has to move whenever that one falls. Ours is our own.
- Swipterm has struck out TestFlight on its page as well; why is not said. Of others that pair a phone with itself, LocSim and Mobile Dive had new public builds there in December,
  after those removals (their own pages, not read again).
- TestFlight for testers inside the team, 100 at most (developer.apple.com/testflight): Apple's page names a review for testers outside only, and there the first build has to be approved.
  Whether an account of one person can take that many is not said on the pages that were read.
