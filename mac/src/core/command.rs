//! What the phone can be told to do at once, without anybody pressing anything on its screen.

/// A button that the phone has, or a keyboard for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// What iOS lays over whatever is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Controls,
    Notifications,
    /// The app switcher.
    Apps,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Buttons one after another, each as often as it says.
    Press(Vec<(Button, u32)>),
    Show(Place),
    /// Turns the screen off, too.
    Lock,
    /// Keeps a picture of the screen among the owner's photos.
    Screenshot,
    /// Dark appearance, or light.
    Dark(bool),
    Restart,
    PowerOff,
    /// Puts a text on the clipboard.
    Copy(String),
    /// Removes the app with this bundle id and all it keeps.
    Uninstall(String),
}
