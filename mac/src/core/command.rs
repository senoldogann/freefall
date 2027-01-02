//! What the phone can be told to do at once, without anybody pressing anything on its screen.

use serde::{Deserialize, Serialize};

/// A button that the phone has, or a keyboard for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    VolumeUp,
    VolumeDown,
    LightUp,
    LightDown,
    Play,
    Pause,
    Next,
    Previous,
}

/// What iOS shows in the place of whatever is open, or lays over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Home,
    Controls,
    Notifications,
    /// The app switcher.
    Apps,
}

/// How everything on the screen looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    /// Dark appearance instead of light.
    Dark,
    /// Without colours.
    Gray,
    LessMotion,
    LessTransparency,
    MoreContrast,
}

/// The size of all letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSize {
    Bigger,
    Smaller,
    /// The one iOS begins with.
    Usual,
    Biggest,
}

/// What iOS calls the sizes, from the smallest on. The five even larger ones need a switch of their own.
const SIZES: [&str; 7] = ["extraSmall", "small", "medium", "large", "extraLarge", "extraExtraLarge", "extraExtraExtraLarge"];

impl TextSize {
    /// The size that is wanted when the letters have this one now. `None` if there is nothing beyond it.
    pub fn after(self, now: &str) -> Option<&'static str> {
        // whoever has one of the largest does not get a bigger one here, but a smaller one
        let at = SIZES.iter().position(|size| *size == now).unwrap_or(SIZES.len());
        let wanted = match self {
            Self::Bigger => at + 1,
            Self::Smaller => at.checked_sub(1)?,
            Self::Usual => 3,
            Self::Biggest => SIZES.len() - 1,
        };
        SIZES.get(wanted).copied().filter(|size| *size != now)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Buttons one after another, each as often as it says.
    Press(Vec<(Button, u32)>),
    Show(Place),
    /// Turns the screen off, too.
    Lock,
    /// Keeps a picture of the screen among the owner's photos.
    Screenshot,
    Look(Look, bool),
    Text(TextSize),
    Restart,
    PowerOff,
    /// Puts a text on the clipboard.
    Copy(String),
    /// Removes the app with this bundle id and all it keeps.
    Uninstall(String),
}

impl Command {
    /// Whether it changes what is in front, keeps a picture of it, or moves everything on it. All others the phone is told whatever is there.
    pub fn takes_the_screen(&self) -> bool {
        match self {
            Self::Press(_) | Self::Look(..) | Self::Copy(_) => false,
            Self::Show(_) | Self::Lock | Self::Screenshot | Self::Text(_) | Self::Restart | Self::PowerOff | Self::Uninstall(_) => true,
        }
    }
}

/// Low-level iOS developer services reached over the tunnel without touching the screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HackOp {
    /// Puts the phone to sleep.
    Sleep,
    /// Injects fake GPS coordinates.
    Gps(f64, f64),
    /// Removes the fake GPS injection.
    ClearGps,
    /// The location scenarios the phone can play.
    Scenarios,
    /// The battery gauge.
    Battery,
    /// The Wi-Fi diagnostic dictionary.
    Wifi,
    /// One live line from the system log.
    Syslog,
    /// Reads what is on the clipboard.
    ClipboardRead,
    /// Puts a text on the clipboard.
    ClipboardWrite(String),
    /// Takes a full-resolution PNG of the screen, reported by its size.
    Screenshot,
    /// Rotates the screen; clockwise when true.
    Rotate(bool),
    /// Sniffs one live network packet.
    Sniff,
    /// The processes running now.
    Ps,
    /// Kills the process with this pid.
    Kill(u64),
    /// Launches the app with this bundle id.
    Launch(String),
    /// Lists a directory on the phone's filesystem.
    Ls(String),
    /// The hardware information dictionary.
    Hardware,
    /// A sysdiagnose capture; the full archive when true, a dry run otherwise.
    Sysdiagnose(bool),
    /// The network information dictionary.
    NetInfo,
    /// Resolves a pid to its executable name.
    Execname(u32),
    /// One raw GDB-R command to the debugserver, with its argument parts.
    Debug(String, Vec<String>),
    /// The WebKit inspector targets.
    WebTargets,
    /// Evaluates JavaScript in a WebKit page.
    WebEval(String, i64, String),
}

impl HackOp {
    /// As `Command::takes_the_screen`. What nobody can tell beforehand takes it, too.
    pub fn takes_the_screen(&self) -> bool {
        match self {
            Self::Sleep | Self::Rotate(_) | Self::Kill(_) | Self::Launch(_) | Self::Debug(..) | Self::WebEval(..) => true,
            Self::Gps(..) | Self::ClearGps | Self::Scenarios | Self::Battery | Self::Wifi | Self::Syslog | Self::ClipboardRead | Self::ClipboardWrite(_) | Self::Screenshot | Self::Sniff | Self::Ps | Self::Ls(_)
            | Self::Hardware | Self::Sysdiagnose(_) | Self::NetInfo | Self::Execname(_) | Self::WebTargets => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_grow_and_shrink_by_one_size_until_there_is_no_other() {
        use TextSize::{Bigger, Biggest, Smaller, Usual};
        for (now, step, expected) in [
            ("large", Bigger, Some("extraLarge")),
            ("large", Smaller, Some("medium")),
            ("extraExtraExtraLarge", Bigger, None),
            ("extraSmall", Smaller, None),
            ("accessibilityLarge", Bigger, None),
            ("accessibilityLarge", Smaller, Some("extraExtraExtraLarge")),
            ("small", Usual, Some("large")),
            ("large", Usual, None),
            ("small", Biggest, Some("extraExtraExtraLarge")),
        ] {
            assert_eq!(step.after(now), expected, "{step:?} after {now}");
        }
    }
}
