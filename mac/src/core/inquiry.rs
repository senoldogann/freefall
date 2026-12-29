//! What the owner is shown when only he can decide something or go on.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inquiry {
    pub question: String,
    /// Whom or what it is about and in which app, for example "Ali, WhatsApp".
    pub place: String,
    /// The text to send, or the name of the control.
    pub content: String,
    /// What the button for yes says.
    pub yes: String,
    /// The entry of the vault in the app that this opens. A yes to it needs his face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<String>,
}

impl Inquiry {
    /// Tells it from the question before and after it. The app says the same with every answer (`Inquiry.id` in `ios/Looks`).
    pub fn id(&self) -> String {
        [self.question.as_str(), &self.place, &self.content].join("\n")
    }
}
