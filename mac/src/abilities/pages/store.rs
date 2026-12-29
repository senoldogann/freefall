//! App Store.

use super::{App, page};

pub const STORE: App = App {
    bundle_id: "com.apple.AppStore",
    pages: &[
        page(&["Güncellemeler", "App Store Güncellemeleri", "Uygulama Güncellemeleri", "Uygulama Güncellemelerim", "Bekleyen Güncellemeler"], &["App Updates", "Updates", "App Store Updates"], "itms-apps://?action=updates"),
        page(&["Apple Arcade", "Arcade"], &["Apple Arcade", "Arcade"], "itms-apps://?action=arcade"),
        page(&["Abonelikler", "Aboneliklerim"], &["Subscriptions", "My Subscriptions"], "itms-apps://apps.apple.com/account/subscriptions"),
    ],
};
