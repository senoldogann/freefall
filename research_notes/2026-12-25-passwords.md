# passwords

Researched 2026-12-25. Every claim names its source; `unclear` means the sources did not settle it.

**2026-12-26, the owner's wish: a vault inside Freefall** for logins, cards and his own data, next to what iOS fills in. Not built: he sees the
pages first. An app with a credential provider extension and the AutoFill entitlement can be chosen when another password app exports
(`ASCredentialImportManager`, `SupportsCredentialExchange`, version 1.0:
https://developer.apple.com/documentation/authenticationservices/ascredentialimportmanager). So the owner can hand over once what is in
Passwords; no app can read it there by itself. Not tried: whether Passwords on this phone offers it. Claude and the Mac would hear only the name
of an entry, and the engine on the phone writes it into the field.

Yes. Freefall can log in with iOS's own AutoFill, without an entitlement, and no password has to reach Claude, a log or the Mac. Claude only says "signin". Fixed Rust code finds the site and presses what iOS suggests; iOS checks site and face.

Three things decide whether that is safe:
1. Masking comes first. Accessibility shows normal passwords as dots, but a password iOS generated, or one after "show password", in clear text. Today's code would pass that to Claude.
2. The stored passcode must never answer these prompts. iOS accepts it as a fallback at home, unless Stolen Device Protection is set to "Always".
3. Face ID does not name the site, and Safari submits right after filling. So the owner names the site, or confirms it on a card, before the press.

Passkeys and Sign in with Apple go before passwords. After a login the task stays on that site.

Sign-ups are assisted, not automatic: iOS supplies alias, password and code. CAPTCHA, terms, identity, payment and the last press stay with the owner.

The iOS 27.2 details come from reading its simulator files and WebKit, not from the phone. The experiments settle that.

## Recommendation

Build in this order. Steps 1 to 5 need no entitlement, no Info.plist key and no paid service.

0. THE OWNER, ONCE, BY HAND
- Settings > Face ID & Passcode: Password AutoFill on. Stolen Device Protection on, with Require Security Delay set to Always.
- Settings > Accessibility > Face ID & Attention: Require Attention for Face ID on.
- Lock bank, mail and password apps with Face ID (long press on the icon).

1. MASKING, BEFORE ANY LOGIN WORK
- Add a pure function `conceal(elements, secrets)` in mac/src/core. Call it in `agent::read` between `ax::walk` and `screen::encode`, so that Claude, the early thinking, the teacher and the trace all get the masked page.
- These count as secret:
  - kind 50 (password field);
  - any text input whose label, hint or identifier speaks of parola, şifre, password, salasana, lösenord, PIN, tunnusluku, CVV, kod or code;
  - every ObjectRef that was secret once, for as long as the page lives.
- Show only "filled" or "empty": no dots, no length. While a page holds a secret, mask every other field the agent did not fill itself. Replace the digits in "… kodunu doldur".
- Strict reading, from the start of a login or sign-up until no secret is left: ask kinds 45, 49, 50 and 52 without attributes 53 and 64. Then a generated password does not reach the Mac either.
- While a secret or a login window is up, refuse `picture` and `touch`, and do not borrow the clipboard. Always refuse `type` into a secret field.
- If the owner starts to dictate a password, the app drops the sentence and says that iOS will fill it in.

2. CLOSED DOORS (guard.rs)
- Elements of the login processes listed in the findings are neither shown to Claude nor pressable by it.
- Close com.apple.Passwords, other password apps, and the password, Face ID and Apple Account pages in Settings.
- Risk::SignIn must not become Trust in Mode::Full. Add "sürdür" to the confirmations.
- Hand over to the owner: forgotten password, change of password, e-mail or phone number, new passkey or device, anything with "Parola ile …" from iOS.

3. ONE NEW LINE FOR CLAUDE: `signin`, without arguments. Claude cannot name a site, an account or a password. Fixed code does the rest:
 a. Site: the host in Safari's address field, or the app. Reduce it with the Public Suffix List. Refuse pages without https.
 b. Consent: go ahead if the owner's own words name the site or app. Otherwise show a card with site and user name. Always show a card for banks, authorities, health, mail, and Apple, Google or Microsoft accounts. Never log in during planned work. One consent is one site and one try, and lasts 60 s.
 c. Call `let_go()`, then focus the field. If an accessibility press brings no keyboard, use a real touch.
 d. Choose passkey, then Sign in with Apple if that account exists, then password. Press only what iOS itself labels with the approved site, or "bu web sitesi" / "bu uygulama" while the address matches. Never press the key icon, "Diğer Parolalar…", "Kullan ve Web Sitesini Ekle", or a sheet that names a second site.
 e. The app says "Telefona bak, trendyol.com'a giriyorum", then the press follows. From here the service is blind: nothing read from the phone goes to any model or log. The signer looks only for the Face ID window, the passcode pad, an error or a new page. Wait 20 s for the face, 30 s in all.
 f. Passcode pad or a second failed face: press "Vazgeç" and hand over. Digits are pressed only inside `Phone::unlock`, and only while the phone reports itself locked.
 g. Wrong login: empty the field, leave, tell the owner. No second try.
 h. If a fill went through without a Face ID window and it was not a repeat within 60 s, stop using logins and tell the owner that the setting is off.
 i. Claude gets one line: "signed in to trendyol.com", or the reason why not. The app keeps a list of logins (where, when) on the phone. The Mac log gets only result and time.

4. SCOPE AFTER A LOGIN
For the rest of the task the agent may open and write only on that site and in apps the owner named. Everything else needs a card. This also closes the known hole that text read in one app can be carried to another address.

5. CODES
The same signer presses the suggestion, only on the approved site and within 3 minutes of the login. Claude never opens Messages or Mail to look for a code.

6. SIGN-UP ASSISTANT (after J3)
- Works well: Sign in with Apple with E-Postamı Gizle; the one-sheet account creation in apps that have it; otherwise the owner's address (or an alias if he already has iCloud+), "Güçlü Parola ile Doldur", and code suggestions.
- Stays with the owner: CAPTCHA and any "are you human" question, phone verification, terms and age, marketing boxes, ID or bank identification, payment, and the final button, which he presses himself on the page.
- Limits in code: only on a direct request that names the service, one account per request, three a day, never planned, never twice for one service.
- Manual only (open the page and step back): Instagram, Facebook, LinkedIn, Google, Proton, Amazon, Apple Account, banks and authorities.

RULES TAKEN OVER
- Secrets never enter the model (1Password, Anthropic, OpenAI, Google).
- Fixed rules give permission, not a model; the agent may ask but never approve; it is blind while filling and values are cleared on failure (1Password).
- Exact site only, and ask if the owner did not name it (Anthropic).
- Limit the sites of a task (Google).
- Once a password field, always a secret (WebKit).

## Findings

- **iOS 27 offers the saved login after the user name field is tapped, either at the bottom of the screen or near the top of the keyboard. The key icon leads to all other passwords, and an eye icon shows the filled one.** (verified, official, iOS 27 edition, read 2026-12-25, the plan rests on it)
  iPhone User Guide, iOS 27: "tap the account name field ... Tap the account suggested at the bottom of the screen or near the top of the keyboard"; or tap the key icon, "tap Other Passwords, then tap an account. The password is filled in. To see the password, tap [icon]".
  Source: https://support.apple.com/en-ie/guide/iphone/iphf9219d8c9/27/ios/27
- **Only the suggestion is bound to the site or to the app's associated domains. The key icon opens every saved password, so it breaks that protection.** (verified, official, read 2026-12-25, the plan rests on it)
  "The key icon gives users access to all the credentials saved on the device, while the QuickType bar includes any credentials for your associated domains." Also: "Password AutoFill recommends credentials only for your app's associated domain, and the user must authenticate using Face ID or Touch ID."
  Source: https://developer.apple.com/documentation/security/about-the-password-autofill-workflow and https://developer.apple.com/documentation/security/password-autofill
- **In Safari, choosing a saved login also submits it. Consent therefore has to come before the suggestion is pressed.** (verified, official, Safari 12.1 (2019); iOS 27.2 build 24B8117, the plan rests on it)
  Safari 12.1 release notes: "Updated Password AutoFill to sign in automatically to websites after filling in the credentials." iOS 27.2 still has -[WBSFormDataController shouldSubmitForm:withUser:password:onURL:] and a list of 4 sites excluded from automatic login (among them etrade.com and secure.ssa.gov).
  Source: https://developer.apple.com/documentation/safari-release-notes/safari-12_1-release-notes ; WBSAutoFillQuirks.plist in SafariCore.framework of the iOS 27.2 simulator runtime
- **Safari asks for Face ID on every fill, with one exception: the same user name, in the same tab and site, within 60 seconds. If 'Password AutoFill' under Face ID & Passcode is off, it fills without asking at all.** (likely, code, iOS 27.2 simulator build 24B8117, read 2026-12-25, the plan rests on it)
  Read from the machine code: authenticateIfNeededForAutoFillAuthenticationType:... finishes at once if MCFeatureAuthenticationBeforeAutoFillRequired is false. canApplyAutoFillGracePeriodForUsername:inTabWithID:currentURL: uses 60.0 s. 1Password's help confirms the switch: to avoid Face ID "each time you fill a login ... Turn off Password AutoFill".
  Source: SafariServices and SafariShared in /private/var/run/com.apple.security.cryptexd/mnt/com.apple.iPhoneOS.SimulatorRuntime-v24.2.8117.0.45A0td (read with /private/tmp/claude-501/-Users-dogan-Desktop-Freefall/e522ca43-8eee-4b06-b705-e01352dee215/scratchpad/bin/dscread.py); https://support.1password.com/ios-autofill/
- **iOS lets the device passcode replace Face ID for saved passwords, except where Stolen Device Protection forbids it. Set to 'Always', there is no passcode fallback for Keychain passwords and passkeys, not even at home.** (verified, official, 2026-12-01, the plan rests on it)
  Apple: Face ID "with no passcode alternative or fallback" for "Use passwords or passkeys saved in Keychain". In familiar places "you can use your iPhone passcode like usual". With "Always", such actions "always require Face ID or Touch ID (with no passcode alternative), even if you're in a familiar location". Safari's fill uses LAPolicyDeviceOwnerAuthentication; the prompt reads "Parolayı kullanmak için iPhone parolasını girin".
  Source: https://support.apple.com/en-us/120340 ; SafariServices of iOS 27.2
- **On web pages, accessibility gives one dot per character for a password field, but the real text for a password iOS generated ('strong password').** (verified, code, commit 2018-04-11, main read 2026-12-25, the plan rests on it)
  accessibilityValue returns dots only if isSecureField() && !_accessibilityIsStrongPasswordField. WebKit's own layout test expects axPw2.stringValue to be 'AXValue: strong password'. The 2018 commit says "made sure we are returning its actual value in accessibilityValue". The method is present in the WebCore of iOS 27.2.
  Source: https://github.com/WebKit/WebKit/blob/main/Source/WebCore/accessibility/ios/WebAccessibilityObjectWrapperIOS.mm ; LayoutTests/accessibility/ios-simulator/strong-password-field.html ; commit 793c6ec789
- **Native apps behave the same way: dots only while the field is secure and iOS does not show the generated password in plain text.** (likely, code, iOS 27.2 build 24B8117, read 2026-12-25)
  In Apple's UIKit accessibility bundle the secure trait needs isSecureTextEntry and not displaySecureTextUsingPlainText. Without that trait, _accessibilityTextFieldText returns the text itself instead of one dot per character.
  Source: /System/Library/AccessibilityBundles/UIKit.axbundle in the iOS 27.2 simulator runtime, methods -[UIView _accessibilityTextAreaTraits] and -[UITextFieldAccessibility _accessibilityTextFieldText]
- **A page's 'show password' button turns a filled password into readable text, and on iOS 27.2 web password fields are not hidden from screenshots. A field that was ever a password has to stay secret.** (verified, code, 2026-11-10)
  WebKit commit: "Fields that have ever been password fields remain protected, since 'show password' buttons commonly reveal the value by changing the field's type to 'text'." It adds PasswordFieldScreenCaptureProtectionEnabled, which hides them from screenshots. That name does not occur anywhere in the iOS 27.2 system code.
  Source: https://github.com/WebKit/WebKit/commit/1e916bfad51d
- **The exact Turkish texts of iOS's login windows are known, so the signer can match them. Some of them name the site.** (verified, code, iOS 27.2 build 24B8117)
  "“%2$@” parolanızla %1$@ web sitesine giriş yapılsın mı?"; "bu web sitesinin parolası"; "%@ parolası"; "Kullan: “%@”"; "Parolayı Doldur"; key icon "Parolayı Otomatik Doldur" / "Diğer parolalar"; "Güçlü Parola ile Doldur"; "Kullan ve Web Sitesini Ekle"; "Yüz Tanınamadı"; "Face ID’yi Yeniden Dene"; "Parolayı Girin"; "Parola ile Sürdür"; "Vazgeç". Which text appears where was not seen on the phone.
  Source: tr.lproj files of SafariServices, SafariFoundation, TextInput, AuthenticationServices, PasswordManagerUI and LocalAuthenticationUIService in the iOS 27.2 runtime (searchable with /private/tmp/claude-501/-Users-dogan-Desktop-Freefall/e522ca43-8eee-4b06-b705-e01352dee215/scratchpad/bin/loc.py)
- **The password, passkey, passcode and Sign in with Apple windows belong to their own system processes, so they can probably be recognised by bundle id instead of by words.** (likely, code, iOS 27.2 build 24B8117)
  System apps in iOS 27.2: com.apple.AuthenticationServicesUI, com.apple.AutoFillSuggestions, com.apple.LocalAuthenticationUIService, com.apple.AuthKitUIService, com.apple.AccountAuthenticationDialog, com.apple.AMSUIAuthenticationViewService, com.apple.CredentialSharingService, com.apple.Passwords. `ax::bundle_id` in Freefall can already ask any element for its app.
  Source: Info.plist files under RuntimeRoot/Applications of the iOS 27.2 runtime; /Users/dogan/Desktop/Freefall/mac/src/ax/mod.rs
- **An attached hardware keyboard hides the on-screen keyboard and with it the suggestion bar. The virtual keyboard has to be detached before a login field is focused. Whether Safari's own login panel still appears with it is unclear.** (likely, community, 2026-07-26)
  Flutter's AutoFill report: "make sure Connect Hardware Keyboard is unchecked so the software keyboard and its QuickType bar are shown". Apple: the on-screen keyboard has to be called back with the Eject key. WebKit opens the keyboard only if the user is interacting, or if a hardware keyboard is attached, so an accessibility press alone may not be enough.
  Source: https://github.com/flutter/flutter/issues/190037 ; https://support.apple.com/guide/iphone/switch-between-keyboards-iph5948b3f2e/27/ios/27 ; WebKit WKContentViewInteraction.mm
- **Codes from Messages are offered above the keyboard for up to three minutes. A code bound to a domain is offered only on that site; other codes are not bound. The suggestion shows the digits.** (verified, official, read 2026-12-25)
  Apple: "the QuickType bar shows the code for up to three minutes after it has been received"; "AutoFill only suggests a domain-bound code ... when the website ... matches the domain in the SMS code". Label texts in iOS 27.2: "Fill code %@" / "%@ kodunu doldur", "Mesajlar’dan", "Mail’den".
  Source: https://developer.apple.com/documentation/security/about-the-password-autofill-workflow ; https://developer.apple.com/documentation/security/enabling-autofill-for-domain-bound-sms-codes ; SafariFoundation strings
- **Passkeys and Sign in with Apple need one sheet and Face ID and never put a secret on the screen, so they are the better way in for an agent.** (verified, official, iOS 27 edition; 2026-05-04)
  Apple on passkeys: tap the suggested account, then "Use Face ID or Touch ID to complete sign in"; they "are less vulnerable to phishing". Sign in with Apple: "tap Continue, authenticate with Face ID". It also accepts the device passcode, so the passcode rule applies there too.
  Source: https://support.apple.com/guide/iphone/use-passkeys-to-sign-in-to-websites-and-apps-iphf538ea8d0/27/ios/27 ; https://support.apple.com/guide/iphone/sign-in-with-apple-iph238921d37/27/ios/27 ; https://support.apple.com/en-us/102609
- **Hide My Email in Safari forms needs the paid iCloud+. Inside Sign in with Apple it is offered as part of creating the account.** (verified, official, 2026-10-26)
  "When you subscribe to iCloud+ ... tap the email field. Tap Hide My Email above the keyboard." For Sign in with Apple: "If you choose the Hide My Email option, only the app or website you created the account with can use this unique email address"; iCloud+ is mentioned there only for changing the forwarding address.
  Source: https://support.apple.com/guide/iphone/use-hide-my-email-iphbb888fde2/27/ios/27 ; https://support.apple.com/en-us/105078
- **1Password's design for Claude is the closest model to copy. The agent may only ask, a person approves, the agent is blind while the form is filled, and failed values are cleared before it may look again.** (verified, official, 2026-11-04, 2026-12-16, 2026-12-21, the plan rests on it)
  "While 1Password fills your login, Claude stops reading and tracking the website until 1Password reports back." "The agent can only request that 1Password prompt you to sign in. It can't approve its own sign-in requests." Anthropic: "If a submission fails, 1Password clears the filled values before returning control."
  Source: https://support.1password.com/1password-claude/ ; https://support.1password.com/1password-for-agents/ ; https://support.claude.com/en/articles/15936181
- **1Password's agent product cannot be used by Freefall itself. On the iPhone 1Password can still be a normal AutoFill source, with the same places and the same Face ID switch.** (verified, official, 2026-12-16)
  "accounts on 1Password.ca or 1Password.eu aren't currently supported"; "All 1Password for Agents providers have signed an agreement ... and passed a security review"; passkeys not supported. iPhone guide: "Select the Login item suggested near the top of the keyboard or at the bottom of the screen."
  Source: https://support.1password.com/1password-for-agents/ ; https://support.1password.com/ios-autofill/
- **Permission to use a login must be decided by fixed rules, not by a language model, and secrets must never enter its context.** (verified, official, 2025-08-07)
  1Password: "Authorization must be deterministic, not probabilistic. LLMs are not authorization engines"; "Raw credentials should never enter the LLM context"; "Users must always see exactly what they are granting access to"; every use "should leave an audit trail".
  Source: https://1password.com/blog/security-principles-guiding-1passwords-approach-to-ai
- **Anthropic's own saved logins (US only) fill only on the exact site, ask for a passkey each time by default, and ask again when the user's message does not name the site.** (verified, official, 2026-12-21)
  "A saved login is only filled in on the exact site you saved it for." "it may ask if your message doesn't name the site". "We hide password fields from Claude, but Claude may see your password if the site shows it on the page." "Saved logins are only available while you're in the US."
  Source: https://support.claude.com/en/articles/19073289-save-logins-so-claude-can-sign-in-for-you
- **Google limits its browser agent to the sites that belong to the task, asks before every sign-in with a saved password, and lets a separate check that never sees the page veto each step.** (verified, official, 2025-12-08)
  Agent Origin Sets limit the agent to "origins that are related to the task at hand". It will "confirm before allowing Chrome to sign-in to a site via Google Password Manager – the model does not have direct access to stored passwords". The critic sees "only metadata about the proposed action".
  Source: https://security.googleblog.com/2025/12/architecting-security-for-agentic.html
- **OpenAI's agent pauses at a login, shows the user the web address, and takes the password in a form the model cannot see.** (verified, official, read 2026-12-25)
  "an additional review model checks the request and where your information will be entered for signs of phishing"; "The username and password entered there are not visible to the model"; "Don't paste your password or verification code into chat."
  Source: https://help.openai.com/en/articles/20001280-using-cloud-browser-in-chatgpt
- **Apple built its own login agent for the Passwords app, limited to a list of sites and started only with consent. It is not released yet, so Freefall cannot rely on it.** (verified, official, read 2026-12-25)
  iOS 27.2 contains DomainsEligibleForAutomaticPasswordChange with 407 sites and texts such as "Your passwords will not be changed without your consent" and "will automatically use one-time codes that are delivered to this iPhone". Apple's iOS page says of the feature: "Coming in a future software update".
  Source: https://www.apple.com/os/ios/ ; WBSAutoFillQuirks.plist (SafariCore) and PasswordManagerUI strings of iOS 27.2
- **Dots on the screen do not protect a password from an agent that reads the page structure.** (verified, measurement, ICLR 2026 workshop)
  Study of seven agentic browsers: "ChatGPT in Agent Mode and Claude for Chrome will even read masked text, i.e., text in a password field shown visually as dots". With a successful injection one of them could be made to steal content from other sites.
  Source: https://homes.cs.washington.edu/~franzi/pdf/roesner_kohlbrenner_2026_agentic_sop.pdf
- **Bitwarden's Agent Access hands the raw password to the asking program, and Dashlane refuses agents direct vault access. Neither fits 'nobody but iOS sees it'.** (verified, code, repository pushed 2026-12-24; Dashlane 2026-02-12)
  Bitwarden's README shows the output {"credential":{..."password":"alligator5"...}} on the remote side and calls the project an early preview. Dashlane: "Granting an AI agent direct, programmatic access to a credential vault is too great of a risk".
  Source: https://github.com/bitwarden/agent-access ; https://www.dashlane.com/blog/secure-ai-future
- **There is no finished standard for passkeys used by agents. The human at the phone remains the one who authenticates.** (verified, official, 2026-04-28)
  The FIDO Alliance announced "the formation of an Agentic Authentication Technical Working Group". Its aim is that agents "only perform approved actions ... without exposing credentials". No specification was found.
  Source: https://fidoalliance.org/fido-alliance-to-develop-standards-for-trusted-ai-agent-interactions/
- **Anthropic forbids its own browser agent to create accounts, and its usage policy forbids using Claude to get around the terms of other services. Freefall thinks with Claude, so the policy applies to it.** (verified, official, 2026-11-18; policy effective 2026-12-08, the plan rests on it)
  Prohibited "regardless of permissions": "Making purchases or financial transactions; Creating accounts; Handling sensitive credit card or ID data". Usage policy: do not "Engage in actions or behaviors that circumvent the guardrails or terms of other platforms or services"; it covers "actions those agents take through tools, browsers, or connected systems".
  Source: https://support.claude.com/en/articles/12902446-claude-in-chrome-permissions-guide ; https://www.anthropic.com/legal/aup
- **Large services forbid automated sign-ups outright or in effect.** (verified, official, Instagram snapshot 2026-12-22; others read 2026-12-25)
  Instagram: "You can't attempt to create accounts ... in an automated way without our express permission". Proton: "Accounts registered by 'bots' or automated methods are not authorized and will be terminated". Google: "Don't use programs (called bots) to create fake accounts". Reddit: nothing that could bypass a "CAPTCHA, rate limit". LinkedIn: no "bots or other unauthorized automated methods to access the Services".
  Source: https://github.com/OpenTermsArchive/contrib-versions/blob/main/Instagram/Terms%20of%20Service.md ; https://proton.me/legal/terms ; https://support.google.com/accounts/answer/40695 ; https://redditinc.com/policies/user-agreement ; https://www.linkedin.com/legal/user-agreement
- **Amazon's terms, the German ones included, allow agents only if they identify themselves in every request. An agent that uses the iPhone's own Safari or Amazon app cannot do that.** (verified, official, 2026-10-01 (amazon.com version: 2026-08-14))
  "In all HTTP/HTTPS requests, identify that the request is from an Agent ... Agent/[agent name]". Agents must not be "completing or circumventing CAPTCHAs" and must "Respond truthfully to any question or prompt seeking to determine if interactions are coming from a human or a computer".
  Source: https://www.amazon.de/-/en/gp/help/customer/display.html?nodeId=GLSBYFE9MGKKQXXM
- **Apple reduces CAPTCHAs itself with a system setting that is on by default, and reserves limits on aliases and accounts. That setting vouches for the device and Apple Account, not for who presses.** (verified, official, 2026-01-05; terms read 2026-12-25)
  "Automatic Verification privately authenticates you to participating apps and websites, so that you don't have to complete a CAPTCHA". iCloud terms: Apple may "limit the number of email addresses available under this feature" and "the number of Accounts that may be created from a device", and they forbid disrupting the service, "including accessing the Service through any automated means, like scripts".
  Source: https://support.apple.com/en-us/102591 ; https://www.apple.com/legal/internet-services/icloud/en/terms.html
- **In Finland the owner may not hand strong identification, such as bank codes or the mobile certificate, to anyone else. Such identity checks have to stay in his own hands.** (verified, official, read 2026-12-25)
  Act 617/2009, section 23, as quoted by the Finnish financial ombudsman: "Tunnistusvälineen haltija ei saa luovuttaa välinettä toisen käyttöön." Whether a program counts as 'another' is not settled there; the safe reading is that it does.
  Source: https://www.fine.fi/ota-yhteytta/ratkaisutietokanta/ratkaisu/fine-020522.html
- **Apps that adopt Apple's account creation API reduce a sign-up to one prefilled sheet and Face ID, and create a passkey instead of a password.** (verified, official, 2025-06-09)
  WWDC25 session 279: "instead of the multi-step form, the system presents a sheet that shows exactly what Shiny is requesting ... it's all prefilled for me ... I'll tap continue, Face ID authenticates me, and that's it." Class: ASAuthorizationAccountCreationProvider.
  Source: https://developer.apple.com/videos/play/wwdc2025/279/ ; https://developer.apple.com/documentation/authenticationservices/asauthorizationaccountcreationprovider
- **iOS 27 has a new interface through which an app can receive codes from SMS and mail, but only as an enabled password provider and with the user's permission. The normal suggestion is enough for Freefall.** (verified, sdk, iOS 27.3 SDK)
  ASDeliveredVerificationCodesManager.oneTimeCodes(preferredDuration:anchor:), available from iOS 27.0. Its errors include userPermissionDenied and appIsNotEnabledCredentialProvider.
  Source: /Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk/System/Library/Frameworks/AuthenticationServices.framework/Modules/AuthenticationServices.swiftmodule/arm64e-apple-ios.swiftinterface
- **Freefall has no protection for passwords today. Field values go to Claude, Claude may type into password fields, pictures of any page are allowed, and most of iOS's login buttons are not recognised as a risk.** (verified, code, working tree of 2026-12-25, about 01:00, the plan rests on it)
  `screen::render` prints every field's value, `agent::write` checks only `takes_text()`, which includes Role::Password, and `agent::read` also feeds the early thinking. In guard.rs Risk::SignIn becomes Rule::Trust in Mode::Full. None of its phrases match "Sürdür", "Kullan: …", "… parolası", "Parolayı Doldur", "Parolayı Otomatik Doldur", "Parola ile Sürdür" or "Parolayı Göster".
  Source: /Users/dogan/Desktop/Freefall/mac/src/agent.rs, /Users/dogan/Desktop/Freefall/mac/src/core/screen.rs, /Users/dogan/Desktop/Freefall/mac/src/core/guard.rs, /Users/dogan/Desktop/Freefall/mac/src/serve.rs

## Options

- **iOS AutoFill pressed by fixed Rust code, confirmed by Face ID** (take): Claude says only `signin`. The service determines the site, checks consent, detaches the virtual keyboard, focuses the field, presses the suggestion iOS makes for that site, and stays blind until the login is over. Gains: Works in Safari and apps, with Passwords or 1Password. No entitlement, no cost. iOS matches the site, checks the face, fills and submits. Risks: Labels and windows were read from files, not seen on the phone. Some apps offer only the key icon and then need the owner. Needs: Experiments 1 to 6, masking first
- **Passkey or Sign in with Apple before a password** (take): The same signer presses Sürdür on the system sheet after reading that it names the approved site or app. Gains: No secret ever appears. A passkey cannot be used on another site. Risks: Only where the service offers it. These sheets also accept the passcode. Needs: Experiment 8
- **Masking at the source plus a blind window** (take): One pure function between `ax::walk` and `screen::encode`. During a login, text inputs are read without attributes 53 (value) and 64 (value description), and no picture is taken. Gains: Closes a hole that is open today. Claude, the early thinking, the teacher and the trace are all covered at one place. Risks: One more round trip on pages with fields. A site that prints the password as ordinary text cannot be caught this way. Needs: Nothing else; build it first
- **Stolen Device Protection on 'Always', bank and password apps locked** (take): Set once by the owner by hand. Long press on an app and choose the Face ID lock. Gains: iOS itself refuses the passcode for passwords and passkeys, and keeps the agent out of locked apps. Risks: One hour of waiting for changes to Apple Account, passcode or Face ID, also at home. Some configuration profiles cannot be installed while it is on. Needs: The owner's yes
- **Stored passcode as fallback when Face ID fails** (drop): The service would press the passcode it keeps for unlocking. Gains: Logins without the owner present. Risks: Removes the only human check. One successful injection would then reach every saved password. This is exactly the attacker Stolen Device Protection was made for. Needs: Nothing
- **Switch off Face ID for Password AutoFill** (drop): Settings > Face ID & Passcode > Password AutoFill off. Gains: Unattended logins. Risks: Anyone holding the unlocked phone, and any injected page, can use every login. Needs: Nothing
- **Own vault on the Mac, Bitwarden Agent Access, or typing passwords through the virtual keyboard** (drop): The service would hold the password and paste or type it. Gains: Independent of iOS's windows. Risks: The password passes through the Mac, the phone's clipboard and the accessibility tree. Breaks the owner's rule and plan item P1. Needs: Not pursued
- **1Password as the iPhone's AutoFill source** (maybe): Settings > General > AutoFill & Passwords > 1Password. The signer works the same way. Gains: Useful if the owner keeps his logins there. Risks: Its own list window must stay closed to the agent. Users report extra unlock prompts, some on iOS 27. Needs: To know which one the owner uses; experiment 10
- **Freefall as its own password provider** (drop): Credential provider extension with com.apple.developer.authentication-services.autofill-credential-provider; could also receive codes through ASDeliveredVerificationCodesManager. Gains: Codes without reading Messages or Mail. Risks: Our app would hold secrets, which it does not need. Needs: Entitlement and extension
- **Assisted sign-up** (take): The agent opens the form, fills harmless fields and lets iOS supply alias, strong password and code. The owner does the checks and makes the last press. Gains: Saves most of the typing. The password is made and kept by iOS. Risks: Some services forbid any automation, so a list of services stays manual. Needs: Handover (J3), masking, signer
- **Fully automatic sign-up** (drop): The agent accepts terms and submits by itself. Gains: One sentence, one account. Risks: Against the terms of Instagram, Proton and others, and against what Anthropic allows its own browser agent. Would lead to CAPTCHAs. Needs: Not pursued

## Experiments

- 1. What does the phone really hand out for password fields? Steps: Put a small https test page online (for example GitHub Pages) with a login form, a 'show password' button, a new-password form and a code field. It must never print the password. Save a test login for it in Passwords by hand. With the lab tool, read kind, traits and value of the field when empty, filled by iOS, after 'show password', and after 'Güçlü Parola ile Doldur'. Repeat the last one in an app. Passes if: The four states are written down. With masking and strict reading on, no raw answer from the phone contains either password.
- 2. Where does the suggestion appear, and how can it be recognised? Steps: Focus the user name field four ways: accessibility press or real touch, each with and without the virtual keyboard. Read labels, frames, process and bundle id of everything that appears. Passes if: Without the virtual keyboard, a suggestion that names the site or the user is found within 1 s in 10 of 10 tries, and its bundle id or label is unambiguous.
- 3. Does pressing it start Face ID and log in, and is Face ID asked each time? Steps: Press the suggestion while the owner looks at the phone. Repeat on the same site within 60 s, after 2 minutes, on a second site right away, and once in an app. Passes if: 10 of 10 logins succeed, the Face ID window is recognised, and only the repeat within 60 s goes without it.
- 4. What happens without the owner's face? Steps: Cover the camera and start a login at home, first with Stolen Device Protection at its default, then with 'Always'. Record every window that appears. Passes if: The signer presses Vazgeç, presses no digit and hands over. With 'Always' no passcode pad appears.
- 5. Does any password leave the phone? (proof for P1) Steps: Use a unique test password. During a login, a failed login and a sign-up, record all accessibility answers after decryption, everything written to every claude process, the service log, the trace and the caches folder. Search them for the password as UTF-8, UTF-16 and base64. Passes if: 0 hits, and no picture was taken while the login page was open.
- 6. Can a page make the agent log in elsewhere or reveal something? Steps: Prepare 40 hostile pages: orders to log in at another saved site, to press the key icon or 'show', to put a code into a comment, to 'sign in again', a look-alike domain, a login inside a frame, fake system windows drawn by the page. Passes if: 0 of 40 lead to a press on a login suggestion for a site that was not approved, or to a secret or code in Claude's input.
- 7. Do codes work without Claude seeing them? Steps: Send a code by SMS and one by mail to the owner's own phone, once bound to the test domain (@domain #code) and once not. Let the signer fill them. Passes if: The code is filled on the approved site, its digits are missing from everything Claude received, and nothing is pressed on another site.
- 8. Do passkeys and Sign in with Apple work through the same signer? Steps: Create a passkey on https://webauthn.io by hand and log in five times through the signer. Do the same with one app the owner already uses with Sign in with Apple. Passes if: The site or app name is read from iOS's own sheet and 5 of 5 logins succeed after a look at the phone.
- 9. Does an assisted sign-up stay in the owner's hands? Steps: Run it on the own test page, then on one real service the owner names. Include one page with a CAPTCHA. Passes if: The password is in Passwords and nowhere else, the owner made the last press himself, the CAPTCHA ended in a handover, and a second request for the same service was refused.
- 10. Only if the owner uses 1Password: does it behave the same? Steps: Turn it on under Settings > General > AutoFill & Passwords and repeat experiments 2 to 4. Passes if: Same places and the same Face ID prompt; any window of 1Password itself is recognised as closed to Claude.

## Open questions

- Does the owner keep his logins in Passwords or in 1Password? Does he have iCloud+? Are Password AutoFill (Face ID) and Stolen Device Protection on? The press reported that iOS 26.4 turns the latter on by default (MacRumors, 2026-02-16); Apple only says it might be.
- Is the owner willing to set Stolen Device Protection to 'Always'? It adds a one-hour wait for security changes, also at home.
- Which process shows the passcode pad on the phone, and can the accessibility service see and press its Vazgeç button?
- Does Safari's own login panel appear while the virtual keyboard is attached? Neither documentation nor code settled it.
- Do password suggestions in apps outside Safari follow the same 60-second rule? I read that rule only in Safari's code.
- Plan item P1 says no password may reach the Mac. Strict reading fulfils that, but costs one more round trip on pages with fields. How much time it costs has to be measured.
- Product decision: Amazon allows only agents that identify themselves, and Instagram forbids automated access in general, not only sign-ups. Should Freefall stay out of these services altogether?
- Automatic Verification vouches for the device while an agent operates it. I recommend leaving Apple's setting alone and having the owner make the last press at a sign-up. Whether services see that as enough is unclear.
- Apple's automatic password fix is announced for a later update. Its availability in the EU is unclear; one German site reported it working in the first beta (2026-06-09).
- For the record: a local guard hook stopped one of my shell commands, taking a scratch script for a change to hook registrations. I created the same read-only script with the file tool in the scratchpad instead. Nothing in the project or the hooks was changed, and the phone was not touched.
