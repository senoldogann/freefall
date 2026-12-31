//! A keyboard that is attached only while it is needed, and texts on their way into a field: they are pasted, so that any language
//! can be written, and the owner gets his clipboard back.

use std::future::Future;
use std::time::Duration;

use idevice::core_device::hid::{KeyboardUsage, MainKeyboardService, UniversalHidServiceClient};
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use idevice::RsdService;

use super::command::close_later;
use super::{Phone, PhoneError, Stream, from, open_stream};
use crate::ax::{self, ObjectRef};
use crate::clipboard::{self, Clipboard, Contents};

/// Until iOS has noticed a new keyboard, its keys go nowhere. On the phone 30 ms were enough 6 of 6 times (`tools/hands.sh keyboard`, 2026-12-29).
const KEYBOARD_ARRIVES: Duration = Duration::from_millis(100);

const KEY_TIME: Duration = Duration::from_millis(15);

/// Keys by their place on a keyboard.
pub mod key {
    pub const A: u16 = 0x04;
    pub const V: u16 = 0x19;
    pub const Q: u16 = 0x14;
    pub const THREE: u16 = 0x20;
    pub const RETURN: u16 = 0x28;
    pub const SPACE: u16 = 0x2c;
    pub const CONTROL: u16 = 0xe0;
    pub const SHIFT: u16 = 0xe1;
    pub const COMMAND: u16 = 0xe3;
}

/// What typing needs, opened ahead of time, because that takes longer than typing.
pub(super) struct Tools {
    pub(super) clipboard: Clipboard,
    pub(super) keys: UniversalHidServiceClient<Stream>,
}

/// A text on its way into a field: the keyboard is attached, and the clipboard holds the text instead of what the owner
/// had there. It has to end in `paste` or `take_back`.
pub struct Typing {
    clipboard: Clipboard,
    keyboard: Keyboard,
    kept: Option<Contents>,
}

impl Typing {
    /// Gives the owner's clipboard back. One that iOS did not let us read cannot come back, so our text at least does
    /// not stay there.
    pub async fn take_back(mut self) -> Result<Keyboard, PhoneError> {
        match self.kept {
            Some(contents) => self.clipboard.restore(contents).await,
            None => self.clipboard.write_text("").await,
        }
        .map_err(from("clipboard"))?;
        Ok(self.keyboard)
    }
}

const KEYS_SERVICE: &str = "com.apple.coredevice.hid.universalhidservice";

pub(super) async fn open_clipboard(tunnel: &AdapterHandle, services: &RsdHandshake) -> Result<Clipboard, PhoneError> {
    Clipboard::open(open_stream(tunnel, services, clipboard::SERVICE).await?).await.map_err(from("clipboard"))
}

pub(super) async fn open_tools(tunnel: AdapterHandle, services: RsdHandshake) -> Result<Tools, PhoneError> {
    let keys = async {
        let stream = open_stream(&tunnel, &services, KEYS_SERVICE).await?;
        UniversalHidServiceClient::from_stream(stream).await.map_err(from("keyboard"))
    };
    let (clipboard, keys) = tokio::try_join!(open_clipboard(&tunnel, &services), keys)?;
    Ok(Tools { clipboard, keys })
}

/// The clipboard is read and filled while iOS gets used to the new keyboard.
async fn take_up(tools: Tools, text: &str) -> Result<Typing, PhoneError> {
    let Tools { mut clipboard, keys } = tools;
    let fill = async {
        let kept = clipboard.read().await;
        (clipboard.write_text(text).await.map_err(from("clipboard")), kept)
    };
    let ((filled, kept), keyboard) = tokio::join!(fill, plug_in(keys));
    match (filled, keyboard) {
        (Ok(()), Ok(keyboard)) => Ok(Typing { clipboard, keyboard, kept }),
        (filled, keyboard) => {
            // the owner's clipboard goes back whatever happened
            if let Some(contents) = kept {
                clipboard.restore(contents).await.map_err(from("clipboard"))?;
            }
            Err(match (filled, keyboard) {
                (Err(error), _) | (_, Err(error)) => error,
                _ => return Err(PhoneError::NotTyped),
            })
        }
    }
}

/// A keyboard that exists only as long as this value, because iOS hides its own while another one is attached.
pub struct Keyboard {
    pub(super) service: UniversalHidServiceClient<Stream>,
    pub(super) board: MainKeyboardService,
}

async fn plug_in(mut service: UniversalHidServiceClient<Stream>) -> Result<Keyboard, PhoneError> {
    let board = service.create_main_keyboard().await.map_err(|error| PhoneError::Keyboard(error.to_string()))?;
    tokio::time::sleep(KEYBOARD_ARRIVES).await;
    Ok(Keyboard { service, board })
}

impl Keyboard {
    pub(super) async fn press(&mut self, combinations: &[&[u16]]) -> Result<(), PhoneError> {
        let broken = |error: &dyn std::fmt::Display| PhoneError::Keyboard(error.to_string());
        for combination in combinations {
            let keys = combination.iter().map(|key| KeyboardUsage::new(*key)).collect::<Result<Vec<_>, _>>().map_err(|error| broken(&error))?;
            // down one after another and up in reverse, as fingers do: Command counts only if it was there first
            for held in (1..=keys.len()).chain((0..keys.len()).rev()) {
                self.service.set_main_keyboard_usages(&mut self.board, keys[..held].iter().copied()).await.map_err(|error| broken(&error))?;
                tokio::time::sleep(KEY_TIME).await;
            }
        }
        Ok(())
    }
}

impl Phone {
    /// Attaches a keyboard and puts `text` on the clipboard. It can go on while the field is being focused, which takes as
    /// long.
    pub fn prepare_typing(&mut self, text: &str) -> impl Future<Output = Result<Typing, PhoneError>> + use<> {
        let (ready, tunnel, services, text) = (self.tools.take(), self.route.tunnel.clone(), self.route.services.clone(), text.to_owned());
        self.keyboard = None;
        async move {
            if let Some(ready) = ready
                && let Ok(Ok(tools)) = ready.await
                && let Ok(typing) = take_up(tools, &text).await
            {
                return Ok(typing);
            }
            // connections that waited for hours may have died in the meantime
            take_up(open_tools(tunnel, services).await?, &text).await
        }
    }

    /// Replaces the text of the focused `field` with `text`, in any language, by pasting it. The keyboard stays until
    /// `let_go`.
    pub async fn paste(&mut self, mut typing: Typing, field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        let typed = self.paste_with(&mut typing.keyboard, field, text).await;
        self.keyboard = Some(typing.take_back().await?);
        self.tools = Some(tokio::spawn(open_tools(self.route.tunnel.clone(), self.route.services.clone())));
        typed
    }

    async fn paste_with(&self, keyboard: &mut Keyboard, field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        let before = ax::look_at(self.eyes(), field).await?.value;
        keyboard.press(&[&[key::COMMAND, key::A], &[key::COMMAND, key::V]]).await?;
        // the owner's own clipboard must not come back before the paste went through, or it would be pasted instead
        if self.wait_for_text(field, &before, text).await? { Ok(()) } else { Err(PhoneError::NotTyped) }
    }

    /// Takes the keyboard away, so that iOS shows its own again, whose Return key says what it does.
    pub fn let_go(&mut self) {
        self.keyboard = None;
    }

    pub async fn press_return(&mut self) -> Result<(), PhoneError> {
        match &mut self.keyboard {
            Some(keyboard) => keyboard.press(&[&[key::RETURN]]).await,
            None => self.press_keys(&[&[key::RETURN]]).await,
        }
    }

    async fn wait_for_text(&self, field: ObjectRef, before: &str, text: &str) -> Result<bool, PhoneError> {
        for _ in 0..40 {
            let now = ax::look_at(self.eyes(), field).await?.value;
            // a password field only shows dots, and an unchanged text needs no change
            if now != before || now == text {
                return Ok(true);
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        Ok(false)
    }

    /// Presses key combinations, for example Return.
    pub async fn press_keys(&mut self, combinations: &[&[u16]]) -> Result<(), PhoneError> {
        let mut keyboard = self.attach_keyboard().await?;
        keyboard.press(combinations).await?;
        // gone at once, a key is lost about every other time while the screen is dark (2026-12-27, iOS 27.2)
        close_later(keyboard);
        Ok(())
    }

    /// For whoever presses several keys one after the other: iOS takes 0.7 to 0.9 s to attach one while the screen is dark (2026-12-31).
    pub(super) async fn attach_keyboard(&mut self) -> Result<Keyboard, PhoneError> {
        plug_in(UniversalHidServiceClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(from("keyboard"))?).await
    }
}
