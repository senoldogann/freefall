//! Carries out what the phone only has to be told: each `Command` goes to the service of iOS that does it.

use std::time::Duration;

use idevice::core_device::{AppServiceClient, ButtonState, ConfigurationServiceClient, DigitizerEdge, DigitizerEventType, DigitizerTarget, IndigoHidClient, UserInterfaceStyle};
use idevice::diagnostics_relay::DiagnosticsRelayClient;
use idevice::{IdeviceError, RsdService};

use super::keys::open_clipboard;
use super::{Phone, PhoneError, from, key};
use crate::core::command::{Button, Command, Look, Place, TextSize};
use crate::core::screen::HOME_SCREEN;

/// A button by its page and its number in the tables for keyboards and remote controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Usage(u64, u64);

const CONSUMER: u64 = 0x0c;

fn usage(button: Button) -> Usage {
    Usage(CONSUMER, match button {
        Button::VolumeUp => 0xe9,
        Button::VolumeDown => 0xea,
        Button::LightUp => 0x6f,
        Button::LightDown => 0x70,
        Button::Play => 0xb0,
        Button::Pause => 0xb1,
        Button::Next => 0xb5,
        Button::Previous => 0xb6,
    })
}

/// How long a button is down, and up before it is pressed again.
const PRESS: Duration = Duration::from_millis(12);
/// A finger that comes in from the edge of the screen: so many movements, each this long.
const MOVES: u32 = 12;
const MOVE: Duration = Duration::from_millis(14);
/// One that comes from the lower edge up to here and stays for a moment opens the app switcher. After 240 ms it was the home screen,
/// after 450 ms it was right every time (2026-12-25, iOS 27.2). A key opens it, too, but then iOS goes on calling the app in front the
/// one from before, and nobody finds the cards.
const HALF_WAY: f64 = 0.62;
const STAY: Duration = Duration::from_millis(480);
/// iOS works off what it was sent after it has arrived, and forgets what is left when the connection closes
/// (github.com/doronz88/pymobiledevice3).
const LINGERING: Duration = Duration::from_millis(400);

impl Phone {
    /// Returns whether there was anything left to do.
    pub async fn perform(&mut self, command: &Command) -> Result<bool, PhoneError> {
        if let Command::Text(size) = command {
            return self.set_text(*size).await;
        }
        self.obey(command).await.map(|()| true)
    }

    async fn obey(&mut self, command: &Command) -> Result<(), PhoneError> {
        match command {
            Command::Press(presses) => self.press_buttons(&presses.iter().map(|(button, times)| (usage(*button), *times)).collect::<Vec<_>>()).await,
            Command::Show(Place::Home) => self.open(HOME_SCREEN, None).await.map(drop),
            Command::Show(Place::Apps) => self.pull_up().await,
            // from the right corner comes Control Center, from anywhere else the notifications
            Command::Show(Place::Controls) => self.pull_down(0.85, 0.35).await,
            Command::Show(Place::Notifications) => self.pull_down(0.25, 0.5).await,
            Command::Lock => self.lock().await,
            Command::Screenshot => self.press_keys(&[&[key::COMMAND, key::SHIFT, key::THREE]]).await,
            Command::Look(look, is_on) => self.set_look(*look, *is_on).await,
            Command::Text(size) => self.set_text(*size).await.map(drop),
            Command::Restart => self.with_power(async |power| power.restart().await).await,
            Command::PowerOff => self.with_power(async |power| power.shutdown().await).await,
            Command::Copy(text) => self.copy(text).await,
            Command::Uninstall(bundle_id) => self.uninstall(bundle_id).await,
        }
    }

    async fn press_buttons(&mut self, presses: &[(Usage, u32)]) -> Result<(), PhoneError> {
        let failed = from("buttons");
        let mut buttons = IndigoHidClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        for (Usage(page, number), times) in presses {
            for _ in 0..*times {
                for state in [ButtonState::Down, ButtonState::Up] {
                    buttons.send_button(*page, *number, state).await.map_err(&failed)?;
                    tokio::time::sleep(PRESS).await;
                }
            }
        }
        close_later(buttons);
        Ok(())
    }

    /// Keeps one button down for a while, as the Action button wants it.
    pub async fn hold_button(&mut self, page: u64, number: u64, time: Duration) -> Result<(), PhoneError> {
        let failed = from("buttons");
        let mut buttons = IndigoHidClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        buttons.send_button(page, number, ButtonState::Down).await.map_err(&failed)?;
        tokio::time::sleep(time).await;
        buttons.send_button(page, number, ButtonState::Up).await.map_err(&failed)?;
        close_later(buttons);
        Ok(())
    }

    /// Brings down what hangs over the upper edge. Only a finger that is said to come from there can do that: one that is
    /// just seen at the edge belongs to the app (github.com/danielpaulus/go-ios). It has to stay at the end, too, or nothing opens
    /// (2026-12-25, iOS 27.2).
    async fn pull_down(&mut self, x: f64, down_to: f64) -> Result<(), PhoneError> {
        self.pull(DigitizerEdge::Top, x, 0.0005, down_to, STAY / 2).await
    }

    /// Opens the app switcher as a finger does.
    async fn pull_up(&mut self) -> Result<(), PhoneError> {
        self.pull(DigitizerEdge::Bottom, 0.5, 0.999, HALF_WAY, STAY).await
    }

    /// A finger that comes from an edge, goes to a place and stays there for a while. It lifts in any case, also if nobody waits for it any
    /// more, as when the phone is locked meanwhile.
    async fn pull(&mut self, edge: DigitizerEdge, x: f64, start: f64, end: f64, stay: Duration) -> Result<(), PhoneError> {
        let failed = from("touch service");
        let mut finger = IndigoHidClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        let pulled = tokio::spawn(async move {
            let mut send = async |y: f64, phase: DigitizerEventType| finger.send_digitizer((x, y), None, phase, edge, DigitizerTarget::MainScreen).await;
            for move_ in 0..=MOVES {
                let y = start + (end - start) * f64::from(move_) / f64::from(MOVES);
                send(y, if move_ == 0 { DigitizerEventType::Start } else { DigitizerEventType::Position }).await?;
                tokio::time::sleep(MOVE).await;
            }
            let since = tokio::time::Instant::now();
            while since.elapsed() < stay {
                send(end, DigitizerEventType::Position).await?;
                tokio::time::sleep(MOVE * 2).await;
            }
            send(end, DigitizerEventType::End).await?;
            close_later(finger);
            Ok(())
        });
        pulled.await.unwrap_or_else(|broken| Err(IdeviceError::Socket(broken.into()))).map_err(failed)
    }

    async fn set_look(&mut self, look: Look, is_on: bool) -> Result<(), PhoneError> {
        let failed = from("appearance");
        let mut settings = ConfigurationServiceClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        let set = match look {
            Look::Dark => settings.set_user_interface_style(if is_on { UserInterfaceStyle::Dark } else { UserInterfaceStyle::Light }).await,
            // a filter that takes all colours away has no strength
            Look::Gray => settings.set_color_filter(is_on, is_on.then_some("Grayscale"), None).await,
            Look::LessMotion => settings.set_reduce_motion(is_on).await,
            Look::LessTransparency => settings.set_reduce_transparency(is_on).await,
            Look::MoreContrast => settings.set_increase_contrast(is_on).await,
        };
        set.map_err(&failed)
    }

    /// Returns whether there is a size beyond the one there was.
    async fn set_text(&mut self, size: TextSize) -> Result<bool, PhoneError> {
        let failed = from("appearance");
        let mut settings = ConfigurationServiceClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        let now = settings.get_device_text_size().await.map_err(&failed)?;
        let Some(wanted) = size.after(&now) else { return Ok(false) };
        settings.set_device_text_size(wanted).await.map_err(&failed)?;
        Ok(true)
    }

    async fn with_power(&mut self, act: impl AsyncFnOnce(&mut DiagnosticsRelayClient) -> Result<(), IdeviceError>) -> Result<(), PhoneError> {
        let failed = from("power");
        let mut power = DiagnosticsRelayClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        act(&mut power).await.map_err(&failed)
    }

    async fn copy(&mut self, text: &str) -> Result<(), PhoneError> {
        let mut clipboard = open_clipboard(&self.route.tunnel, &self.route.services).await?;
        clipboard.write_text(text).await.map_err(from("clipboard"))
    }

    async fn uninstall(&mut self, bundle_id: &str) -> Result<(), PhoneError> {
        let failed = from("app service");
        let mut apps = AppServiceClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        apps.uninstall_app(bundle_id).await.map_err(&failed)
    }
}

pub(super) fn close_later<T: Send + 'static>(connection: T) {
    tokio::spawn(async move {
        tokio::time::sleep(LINGERING).await;
        drop(connection);
    });
}
