# Faster hands, and a frame where they press (2026-12-29)

The frame was built (#257), worked on the phone, and was taken out again the same evening (`feat/no-touch-marks`): the owner does not want to see it.
What is written about it below says how it was done.

Read in our log, in iOS 27.2 itself (simulator 24B8117) and in the source of others. **The phone was not there:** what only it can tell is a row of `tools/hands.sh`.

**Where the time of a step goes** (log of 26 to 29 December, steps and the tunnel's diary). Tap 0.6 s: nearly all of it is iOS until the page changes (0.45 to 0.6 s of it on the phone itself).
Tap refused 2.2 s: 0.9 s of waiting for the name, then scrolling for it. Type 1.4 s: 0.54 on the phone, 0.25 of them until iOS notices the keyboard. Enter 3.1 s: 0.7 for the
key, 0.5 until something changes, the rest is not in the log (the second opinion, probably). Read down 2.8 s: five pages of 0.5 s, of which one look of 0.06 s may be one too many. From a step to
the next question 0.34 s after a tap, 2.4 s with a picture.

| idea | expected | source or measurement | |
|---|---|---|---|
| The page read last counts as the first of the two looks that must agree | 0.06 s for each thought | simulated phone: 6 → 5 readings, 1,900 → 1,840 ms; at home it was always so | **built** |
| A name that is not on a page seen at rest is looked for after 0.3 instead of 0.9 s | 0.6 s for each tap in vain | simulated phone: 1,810 → 1,210 ms | **built** |
| The same first rule for every page of `read down` | 0.06 s a page | a page that is only just moving could pass for still, and lines be lost | lab `still` |
| Return uses the keyboard connection that waits for the next text | up to 0.4 s | diary: 0.68 s for Return; `press_return` connects anew after `let_go` | lab `return` |
| Less than 250 ms until a new keyboard is used | 0.1 to 0.2 s for each text | our own number, never tried lower | lab `keyboard` |
| Reduce Motion while the agent works | 0.1 to 0.3 s (guess) for each new page | [Appium](https://appium.github.io/appium-xcuitest-driver/11.0/reference/settings/) has the switch, [one user](https://discuss.appium.io/t/appium-and-ios-apps-using-swiftui/42405) saw no effect on a phone. With cross-fades the [layout can stay wrong](https://developer.apple.com/forums/thread/804413) after a keyboard. If the app dies it stays on: it would have to be written down first | lab `motion` |
| A finger instead of a press by accessibility | none (guess) | [Pinky](https://github.com/DIYgod/pinky/blob/main/docs/notes/ios.md): 0.33 s from the finger to the first new picture, 0.06 of it the finger | lab `press` |
| A text set as the value of its field | 0.4 s | nobody was found who does it; the app may not hear of it | lab `write` |
| Keys instead of pasting | slower | Pinky pastes as we do; keys follow the owner's keyboard, and on iOS 27 [letters get lost](https://developer.apple.com/forums/thread/849249) | dropped |
| Knowing from the video of the screen that a page is still | unknown | Pinky does it; a stream costs battery, and a loading page is still, too | dropped |
| More questions to the reader at a time | none | 48 already; while a page slides iOS answers each one slower (Pinky) | dropped |

**The frame.** The service that reads the screen (`remoteAXService`) is the class `AXAuditDevicesAppRemoteServer` and answers three methods, none of them draws. All others belong to `XADAuditServer`
behind `…remoteserver`: it needs a second connection, after a check-in. `deviceInspectorPreviewOnElement:` takes an `AXAuditElement` with 20 bytes, and our reader tells exactly these for attribute 60, without asking the app
(compared in the simulator). `ShowVisuals:` draws the frame of nothing a moment later, so the element has to follow it, not come with it. A program that was ended took its frame along after 3 ms.
[ipb](https://github.com/ipbtools/ipb/blob/main/docs/protocol.md) saw the frame on an iPhone 13 Pro with 27.0. In the simulator its window came and went, but no picture showed the frame itself.
Never used: `SetMonitoredEventType:` ([go-ios](https://github.com/danielpaulus/go-ios/blob/main/ios/accessibility/accessibility_control.go): takes every touch on iOS 27) and `FetchElementAtNormalizedDeviceCoordinate:` (nothing on an iPhone, ipb).

Other ways: a pointer drawn by AssistiveTouch needs that setting and a mouse, changes how the phone behaves for him and moves only to a point (dropped, not tried); the island has no place on the page and
says already what is pressed.

**What can go wrong.** iOS asks the app for the frame of the element. If a press leads to another app at that moment, the first one may fall asleep over the question, and the reader with it, until the guard ends it after 2 s
(`mac/src/phone/reader.rs`). So the switch stays off until `hands.sh mark` and a day of use have shown nothing of the kind.

**On the phone** (2026-12-29, home Wi-Fi, iOS 27.2 beta 4). The frame is seen, goes away by itself, lets 4 of 4 fingers through and costs nothing: 290 ms without, 295 with it. A new keyboard is heard after
30 ms already, 6 of 6 times: we wait 100 instead of 250 now. No win: a page further down (523 ms either way) and Return over the open connection (665 and 650). A text set as the value of its field
stands there after 27 instead of 559 ms, but the app does not hear of it, so it is not taken. Whoever connects right after another program has left finds the reader stuck: `hands.sh` waits 6 s now, and prints
the error instead of an empty table.
The same evening: a finger instead of a press by accessibility 271 instead of 273 ms until the page changes, and Reduce Motion 471 instead of 475 ms until the page is still (four presses each, in Ayarlar).
Neither is a win, so neither is taken. `hands.sh` found the reader stuck again until it also waited between its own two connections.
