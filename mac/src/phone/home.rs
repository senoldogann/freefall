//! The home screen: what lies where, and laying it anew.

use idevice::RsdService;
use idevice::springboardservices::SpringBoardServicesClient;
use plist::Value;

use super::{Phone, PhoneError, from};
use crate::core::layout::Installed;

/// The form in which iOS tells folders with several pages, too.
const FORMAT: &str = "2";

impl Phone {
    /// What lies where, as iOS tells it, and everything that is installed.
    pub async fn home_screen(&mut self) -> Result<(Value, Vec<Installed>), PhoneError> {
        let failed = from("home screen");
        let mut springboard = SpringBoardServicesClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        let told = springboard.get_icon_state(Some(FORMAT)).await.map_err(&failed)?;
        let apps = self.look_up(&["CFBundleIdentifier", "CFBundleDisplayName", "CFBundleName", "SBAppTags"]).await.map_err(from("list of apps"))?;
        Ok((told, apps.iter().map(|(id, app)| installed(id, app)).collect()))
    }

    pub async fn arrange(&mut self, layout: Value) -> Result<(), PhoneError> {
        let failed = from("home screen");
        let mut springboard = SpringBoardServicesClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(&failed)?;
        springboard.set_icon_state(layout).await.map_err(&failed)?;
        // it answers when it is done, without saying what came of it, and whoever has gone by then may not be served
        let length = springboard.idevice.read_raw(4).await.map_err(&failed)?;
        let length = <[u8; 4]>::try_from(length).map(u32::from_be_bytes).unwrap_or_default();
        springboard.idevice.read_raw(length as usize).await.map(drop).map_err(&failed)
    }
}

fn installed(id: &str, app: &Value) -> Installed {
    let field = |name: &str| app.as_dictionary().and_then(|app| app.get(name));
    let name = field("CFBundleDisplayName").or(field("CFBundleName")).and_then(Value::as_string).unwrap_or(id);
    let is_hidden = field("SBAppTags").and_then(Value::as_array).is_some_and(|tags| tags.iter().any(|tag| tag.as_string() == Some("hidden")));
    Installed { id: id.to_owned(), name: name.to_owned(), is_hidden }
}
