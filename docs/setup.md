# Setting Freefall up by hand

`tools/setup.sh` does all of this. Here are its steps, for whoever wants to take them alone or has to find out which one fails.

**1. The tools.** Xcode 27.2 or later, chosen with `xcode-select` and opened once, so that its licence is accepted and its first start is done.
Rust comes from [rustup.rs](https://rustup.rs); open a new terminal afterwards.

```sh
brew install xcodegen
brew install go            # only with a paid account: the app's tunnel needs it
rustup target add aarch64-apple-ios
xcodebuild -downloadComponent MetalToolchain
```

If the build says that the iOS platform is not installed, `xcodebuild -downloadPlatform iOS` brings it.

**2. Your phone and your team.** Create the file `tools/local.env`:

```sh
FREEFALL_PHONE=00008150-XXXXXXXXXXXXXXXX
FREEFALL_MODEL=iPhone18,2
FREEFALL_TEAM=XXXXXXXXXX
FREEFALL_APP=com.example.freefall
```

`xcrun devicectl list devices` knows the first two. The team id of a paid account is under
[Membership details](https://developer.apple.com/account). `FREEFALL_APP` is any identifier of your own: Apple gives one to a single team.

With a free account add one line. It builds the app of `ios/free.yml`, without the tunnel and without Apple's weather:

```sh
FREEFALL_PROJECT=free.yml
```

Should the account become a paid one later, take that line out again and name the new team.

**3. Build and install**, with the iPhone on a cable and unlocked.

```sh
tools/build-app.sh
tools/build-mac.sh
source tools/local.env
~/Library/Caches/freefall/target/release/freefall install --phone "$FREEFALL_PHONE"
```

With a free account, trust your developer account on the phone under Settings, General, VPN & Device Management, and do step 3 again every seven days.
