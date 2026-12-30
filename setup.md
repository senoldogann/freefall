# Task: Freefall is set up with one command, and without a paid Apple account

Branch: `claude/setup-in-one-command`

## Why

Nobody but the author has set Freefall up so far, and the setup is what stops people. Today it is four steps in `README.md` ("Try it"): install tools, look up
three values and write `tools/local.env` by hand, run two build scripts, install the service. And it needs a paid membership, only because of two capabilities:
the packet tunnel (`FreefallRoute`) and WeatherKit. At home the Mac reaches the phone over Wi-Fi without that tunnel already (`mac/src/neighbour.rs`), and for the
weather the app falls back to Apple's app when Apple refuses (`ios/App/Hands.swift`).

Wanted: `git clone … && cd freefall && tools/setup.sh`, a phone on a cable, and that is all. With a free account, too.

## Part 1: `tools/setup.sh` (zsh, like its neighbours; it must run on a Mac with nothing but Xcode)

1. **Checks what is there** and says for each missing thing in one plain sentence what it is and how it is had: Apple silicon; Xcode 27.2 or later, chosen with
   `xcode-select`, its licence accepted and first launch done (`xcodebuild -checkFirstLaunchStatus`); Homebrew; `xcodegen`; `go` (only with a paid account, the tunnel
   needs it); `rustup` with the stable toolchain and the target `aarch64-apple-ios`; the Metal toolchain (`xcrun metal --version` fails without it). What it can install by
   itself (`brew install …`, `rustup target add …`, `xcodebuild -downloadComponent MetalToolchain`) it lists and does after ONE yes. Homebrew, Xcode and rustup
   themselves it does not install, it says where they are had.
2. **Finds the phone** with `xcrun devicectl list devices --json-output <file>`. One iPhone that fits: take it and say which. Several: a numbered choice. None: say what is
   missing for the one that comes closest (cable, unlock and "Trust", Developer Mode, iOS older than 27.2), never only "not found".
3. **Finds the team** in Xcode's own settings (below). One: take it. Several: a numbered choice, paid ones first. None: Xcode, Settings, Accounts, sign in, run this again.
4. **Writes `tools/local.env`** (`FREEFALL_PHONE`, `FREEFALL_MODEL`, `FREEFALL_TEAM`, and in a new file `FREEFALL_APP`, made from the team so that it is unique, such as
   `app.freefall.<team in small letters>`). A file that is there already is completed, not rewritten: every line in it stays as it is, and `FREEFALL_APP` is NOT added to an old
   file, because then a second app would be installed beside the first. Written whole or not at all.
5. **Builds and installs** with the scripts that exist: `tools/build-app.sh`, `tools/build-mac.sh`, then `freefall install --phone …`. It stops at the first that fails and
   says which one and where its log is.
6. **Says what is left for the owner to do** on the phone, in at most five lines: with a free account trust the developer under Settings, General, VPN & Device
   Management; open Freefall; allow this Mac with the face; allow the microphone; what to say first.

Run a second time, it must do no harm: it finds everything done, builds and installs anew. (With a free account that is what the owner does every seven days, because
Apple lets such an app run for seven days only. Say so.)

## Part 2: an app without the two capabilities, for a free account

- `ios/free.yml`, in the way of `ios/side-button.yml` (XcodeGen, `include: [project.yml]`; a list is replaced with the suffix `:REPLACE`): no target `FreefallRoute`, neither as a
  dependency of the app nor built, and no entitlements in the app.
- `tools/local.env` may say `FREEFALL_PROJECT=free.yml`; `tools/build-app.sh` takes that when no second argument is given, and then does not build `route/` and `tailnet/`, so that `go` is not needed.
  The setup writes it when the chosen team is a free one. Nothing changes for whoever has no such line.
- In the app, what needs the tunnel must not be offered in such a build: the pages behind "On the go" and "Set up without a Mac" (`ios/App/OutsidePage.swift`, `SetupPage.swift`, `PairingPage.swift`,
  their rows in `SettingsView.swift`, and what `OwnWay.swift` asks iOS for). Best is one place that says whether the extension is in this app at all
  (`Bundle.main`, `PlugIns/FreefallRoute.appex`), asked everywhere. The same place answers for the weather, so that nobody waits up to ten seconds for a refusal that is known. Do not show a
  dead button with an explanation; show nothing. Texts that send the owner to those pages (search for them) must not do so in such a build.

## Part 3: the README

"Try it" shrinks to what is left: what is needed (a paid membership is no longer needed for use at home; say what a free account does not give: the way outside without another VPN,
the phone without a Mac, Apple's weather service, and that the app has to be renewed every seven days), the clone, the one command, what to do on the phone. Keep "Good to know". Move the steps by hand into
`docs/setup.md` for whoever wants them. Say honestly that a free account has not been tried yet.

## Facts, taken from a real Mac today (Xcode 27.3, macOS 26.6), values made up

`xcrun devicectl list devices --json-output f.json` writes this. Simulators and phones that are not there are in the list, too. The old fields `hardwareProperties`, `deviceProperties` and
`connectionProperties` are deprecated in it ("Use the 'properties' dictionary instead"); of the hardware use `productFamily`, `osPlatform` and `fidelity`.

```json
{"info": {"jsonVersion": 6}, "result": {"devices": [
  {"identifier": "11111111-2222-3333-4444-555555555555", "properties": {
    "connection": {"pairingState": "paired", "state": "disconnected", "transportType": "localNetwork"},
    "hardware": {"productFamily": "iPhone", "osPlatform": "iOS", "fidelity": "physical", "productType": "iPhone18,2", "marketingName": "iPhone 17 Pro Max", "udid": "00008150-000A1B2C3D4E5F60"},
    "software": {"osVersionNumber": {"components": [27, 2, 0, 0, 0], "originalComponentsCount": 2, "stringValue": "27.2"}},
    "state": {"name": "A phone", "bootState": "booted", "developerModeStatus": {"enabled": {}}}}},
  {"identifier": "…", "properties": {
    "connection": {"pairingState": "paired", "state": "unavailable"},
    "hardware": {"…": "an iPhone 11 with iOS 27.3 that is not here"}}},
  {"identifier": "…", "properties": {
    "connection": {"pairingState": "paired", "state": "disconnected", "transportType": "sameMachine"},
    "hardware": {"productFamily": "iPhone", "osPlatform": "iOS", "fidelity": "simulated", "productType": "iPhone18,1"}}}
]}}
```

`transportType` is `wired` on a cable and missing when the phone is not there (`state` is `unavailable` then). `state` is `disconnected` also for a phone that can be used at once. How
`developerModeStatus` looks when it is off was not seen: take anything but `enabled` for off.

`defaults export com.apple.dt.Xcode -` writes a property list. In it `IDEProvisioningTeamByIdentifier` is a dictionary from an account to an array of teams:
`{"teamID": "AB12CD34EF", "teamName": "…", "teamType": "Individual", "isFreeProvisioningTeam": false}`. `isFreeProvisioningTeam` tells a free account from a paid one. The names are private: show the team
to the owner on the screen when he has to choose, and write only the id into the file.

Xcode's own list of capabilities (`DVTPortalCachedPortalCapabilities.json`) says that a free account cannot sign `NETWORK_EXTENSIONS` and `WEATHERKIT`; nothing else in `ios/project.yml` is a
capability that has to be signed for.

Python 3 comes with Xcode; read JSON and property lists with `python3 -I`, as `tools/appledoc.py` is run.

## Proof

- `tools/test-setup.sh`: runs the setup in a copy of the repository with made-up programs in front of `PATH` (`xcrun`, `xcodebuild`, `defaults`, `brew`, `rustup`, `uname`, the build scripts), and compares what
  is written and said: one phone and one paid team; a free team; two phones and two teams with a choice; no phone, a phone without Developer Mode, a phone that is too old; no team; an old `local.env`
  with a line of its own and without `FREEFALL_APP`; a tool that is missing, with yes and with no; a build that fails. `zsh` is had with `apt`. Show that a test fails when what it checks is taken out.
- `xcodegen` cannot build here, but the YAML can be read: check that `free.yml` holds no trace of the route and no entitlements after the merge, as far as that is possible without a Mac.
- The Swift part cannot be compiled here. Keep it so small that it can be proved by reading, and put what can be a pure function under a test in `ios/Tests`.
