//! Carries out what the phone only has to be told: each `Command` goes to the service of iOS that does it.

use std::time::Duration;

use idevice::core_device::{AppServiceClient, ButtonState, ConfigurationServiceClient, DigitizerEdge, DigitizerEventType, DigitizerTarget, IndigoHidClient, UserInterfaceStyle};
use idevice::diagnostics_relay::DiagnosticsRelayClient;
use idevice::{IdeviceError, RsdService};

use super::keys::open_clipboard;
use super::{Phone, PhoneError, from, key};
use crate::core::command::{Button, Command, Place};

/// A button by its page and its number in the tables for keyboards and remote controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Usage(u64, u64);

const CONSUMER: u64 = 0x0c;
/// The key of Apple's keyboards that shows all windows. It opens the app switcher at once, for which Xcode presses the home
/// button twice (github.com/ipbtools/ipb, iOS 27.0).
const ALL_WINDOWS: Usage = Usage(0xff01, 0x10);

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
/// iOS works off what it was sent after it has arrived, and forgets what is left when the connection closes
/// (github.com/doronz88/pymobiledevice3).
const LINGERING: Duration = Duration::from_millis(400);

impl Phone {
    pub async fn perform(&mut self, command: &Command) -> Result<(), PhoneError> {
        match command {
            Command::Press(presses) => self.press_buttons(&presses.iter().map(|(button, times)| (usage(*button), *times)).collect::<Vec<_>>()).await,
            Command::Show(Place::Apps) => self.press_buttons(&[(ALL_WINDOWS, 1)]).await,
            // from the right corner comes Control Center, from anywhere else the notifications
            Command::Show(Place::Controls) => self.pull_down(0.92).await,
            Command::Show(Place::Notifications) => self.pull_down(0.25).await,
            Command::Lock => self.lock().await,
            Command::Screenshot => self.press_keys(&[&[key::COMMAND, key::SHIFT, key::THREE]]).await,
            Command::Dark(is_dark) => self.set_dark(*is_dark).await,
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

    /// Brings down what hangs over the upper edge. Only a finger that is said to come from there can do that: one that is
    /// just seen at the edge belongs to the app (github.com/danielpaulus/go-ios).
    async fn pull_down(&mut self, x: f64) -> Result<(), PhoneError> {
        let failed = from("touch service");
        let mut finger = IndigoHidClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        for move_ in 0..=MOVES {
            let phase = if move_ == 0 { DigitizerEventType::Start } else { DigitizerEventType::Position };
            finger.send_digitizer((x, 0.6 * f64::from(move_) / f64::from(MOVES)), None, phase, DigitizerEdge::Top, DigitizerTarget::MainScreen).await.map_err(&failed)?;
            tokio::time::sleep(MOVE).await;
        }
        finger.send_digitizer((x, 0.6), None, DigitizerEventType::End, DigitizerEdge::Top, DigitizerTarget::MainScreen).await.map_err(&failed)?;
        close_later(finger);
        Ok(())
    }

    async fn set_dark(&mut self, is_dark: bool) -> Result<(), PhoneError> {
        let failed = from("appearance");
        let mut settings = ConfigurationServiceClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        let style = if is_dark { UserInterfaceStyle::Dark } else { UserInterfaceStyle::Light };
        settings.set_user_interface_style(style).await.map_err(&failed)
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

fn close_later<T: Send + 'static>(connection: T) {
    tokio::spawn(async move {
        tokio::time::sleep(LINGERING).await;
        drop(connection);
    });
}
