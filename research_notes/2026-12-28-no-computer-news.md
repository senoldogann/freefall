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

## Who pays for the thinking on the phone (read 2026-12-28, evening)

- **A key with the monthly API credits of the plan is the allowed way.** Max gets 100 and Ultra 200 dollars a month; Team 20 for each standard and 100 for each premium
  seat, in one pot of at most 500. Free, Pro and Enterprise get none. "Use them to build Claude into your own apps and agents with the Claude API." They expire at the end of
  each month, and without other credits requests simply stop then. A Team's owner links a Console organization once, on claude.ai in a browser, and the link can be changed
  only by support (support.claude.com, article 17154008; platform.claude.com, "API credits for subscribers").
- **"Ask Claude" is not a way for an agent.** The page of the intent speaks of processing Claude's responses in a shortcut, runs without opening the app and counts toward the
  plan (article 10263469, iOS 18 and later), but says nothing about what it gives back, about files, or about choosing a model: it takes the one the Claude app shows. And the consumer
  terms forbid access "through automated or non-human means" except with an API key or where Anthropic permits it (section 3, item 7, in force since 2025-10-08). A shortcut that the
  owner starts by hand is one thing, an agent that asks twenty times for each request another. Whether Anthropic would permit it was not asked.
- How long an answer of "Ask Claude" takes, nobody has published.

## What Apple's review says to an app like this (read 2026-12-28, evening)

- **TestFlight is not outside the rules.** "Any app submitted for beta distribution via TestFlight should be intended for public distribution and should comply with the App Review
  Guidelines" (2.2), and "Apps may only use public APIs ... for their intended purposes" (2.5.1). What Freefall reads and presses with, the pairing and the developer services, is no
  public API. So a refusal is likely enough to plan for, although one app of this kind is openly there; what its maker told the review is not public.
- Since 2026-10-16 a rule of its own forbids "hidden, dormant, or undocumented features"; hiding them can cost the developer account (2.5.19,
  developer.apple.com/news/?id=92th7e5i). So everything is told to the review, or nothing is submitted. A paid build to testers is not allowed there either (2.2).
- Personal data that goes to somebody else's AI needs the owner's explicit yes first (5.1.2(i)). The app needs that page for others in any case.
- Of LocalDevVPN only its maker's word is public that it was taken down; Apple's reason is not. No refusal of a named app since October was found with its rule.
- **What this means:** for the owner nothing changes, his own team signs the app and no review is asked. For others the question to Apple comes before any work that is only for them.

## What Anthropic keeps, with the plan and with a key (read 2026-12-28)

The same either way: requests and answers normally up to 30 days, no training with them unless somebody allows it or sends feedback. What was flagged as misuse is kept for up to two
years. Zero retention is a contract of its own and comes with neither a Team plan nor a key (code.claude.com/docs/en/data-usage; privacy.claude.com, articles 7996866 of
2026-07-01 and 7996868 of 2026-08-18). Claude Code would also keep its conversations on the Mac as plain files; Freefall starts it with `--no-session-persistence`, so it does not. So moving the thinking from the
plan to a key changes who pays and not what is kept.

## What the pairing survives (read 2026-12-28)

Apple writes only of pairing with a computer; that the same holds for a phone paired with itself is assumed, not proved.

| What happens | The pairing | Who says so |
|---|---|---|
| A restart | stays, but nobody gets in before the phone was unlocked once | Apple, Platform Security, "Pairing model security in iOS" (support.apple.com/guide/security/secadb5b6434) |
| The passcode is changed | ends | the makers of pymobiledevice3 and StikDebug, from use; Apple says nothing |
| The passcode is removed | probably ends | nobody says it for the owner's own settings |
| "Reset Location & Privacy" or "Reset Network Settings" | ends | Apple, same page |
| 30 days without use | ends | Apple, same page; what counts as use is written nowhere |
| An update of iOS | may end | users of SideStore; Apple says nothing. Seen by ourselves at the next update |
| Erasing the phone | ends | Apple, deployment guide |

So the page for the pairing has to be there not only for the first day: after a new passcode and after an update the app looks whether it is still let in, and leads him to
"Pair with Freefall" again if not.
