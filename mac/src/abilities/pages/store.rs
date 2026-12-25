//! App Store.

use super::{App, page};

pub const STORE: App = App {
    bundle_id: "com.apple.AppStore",
    pages: &[
        page(&["Güncellemeler", "App Store Güncellemeleri", "Uygulama Güncellemeleri", "Uygulama Güncellemelerim", "Bekleyen Güncellemeler"], "itms-apps://?action=updates"),
        page(&["Apple Arcade", "Arcade"], "itms-apps://?action=arcade"),
        page(&["Abonelikler", "Aboneliklerim"], "itms-apps://apps.apple.com/account/subscriptions"),
    ],
};
