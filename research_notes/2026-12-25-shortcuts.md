# Shortcuts as hands without a screen

Idea: one shortcut called "Freefall" that does whatever our app tells it, started without anybody touching the phone. It would
reach what neither the accessibility service nor the services for developers can do without showing it, and it would not need the Mac.

Everything here was read in iOS 27.2 itself (24B5110a, the phone's own code as Xcode copied it; Turkish texts from the simulator
runtime of 27.2) and in the SDK. **Nothing of it was tried on the phone yet.**

## What starts it

- `WFNotificationTrigger` in `WorkflowKit`: "Automatically runs this shortcut when you receive a notification from the specified app."
  ("Bir uygulamadan bildirim aldığımda"). The automation gets title, subtitle and text of the notification as its input, and can be
  limited to some of them. So our app posts a silent notification, and iOS runs the shortcut in the background.
- Two of its messages say what may go wrong: "Notification trigger not firing due to failed Spotlight content hydration" (the text is
  fetched from the search index, so the notification must not be taken back too early) and "… PauseLoop" (iOS stops an automation that
  starts itself).
- Other triggers: a keyboard that is connected (`WFKeyboardTrigger`; ours would do it whenever something is typed), an app that is
  opened, a focus, low power mode, a message, Wi-Fi, Bluetooth, a screenshot.
- `RunSystemShortcutIntent` (SDK, iOS 27.0) runs a shortcut from a button in a widget and "doesn't provide functionality in other
  contexts" (Apple's documentation). It needs a finger, or ours, on a page where the widget is.
- `shortcuts://run-shortcut` works, too, but brings the app Kestirmeler to the front.

## What it could do (402 actions in the phone's code)

- Switches: `wifi.set`, `bluetooth.set`, `cellulardata.set`, `airplanemode.set`, `lowpowermode.set`, `personalhotspot.set`, `vpn.set`,
  `dnd.set` (every focus), `orientationlock.set`, `flashlight`, `nightshift.set`, `truetone.set`, `display.always`,
  `silenceunknowncallers.set`, `setairdropreceiving`, `appearance`, `setvolume` and `setbrightness` to an exact value.
- Things: `sendmessage`, `sendemail`, `playmusic`, `setplaybackdestination`, `homeaccessory`, `takephoto`, `appendnote`,
  `health.quantity.log`, `getwifi`, `getcurrentlocation`, `getcurrentsong`, `getbatterylevel`, `runsshscript`.
- **Eyes**: `getonscreencontent`, "what is on the screen", for the app in front.
- **A brain**: `askllm`, "Use Model": Apple's model on the phone or its larger one in Private Cloud Compute, free and without a key. An
  app of its own needs an entitlement for that (see `2026-12-25-without-mac.md`), a shortcut does not.

The last two together would be an agent on the phone for simple things while the Mac is away.

## How it gets there

`shortcuts sign` on the Mac signs a file that was written by a program; the phone offers "Kestirme Ekle" when it is opened. The
automation itself can only be made on the phone, in the app Kestirmeler: Otomasyon, Bildirim, Freefall, "Hemen Çalıştır". Both take
the owner's word, and the app Kestirmeler is not among those he allowed for tests so far (asked on 2026-12-25).

## Proof, in this order, each a reason to stop

1. An automation "notification from Freefall → torch on": does it run while another app is in front, how long after the notification,
   and does the owner see anything?
2. The same with the phone locked.
3. The text of the notification arrives in the shortcut, and an intent of ours hands the result back.
4. `getonscreencontent`: what comes, from how many apps, and does iOS ask each time?
5. `askllm` with the larger model: the 40 decisions of `lab/model-bench`, in Turkish; time and daily limit.
