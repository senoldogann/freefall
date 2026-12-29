//! Kişiler.

use super::{App, page};

pub const CONTACTS: App = App {
    bundle_id: "com.apple.MobileAddressBook",
    pages: &[
        page(&["Kartım", "Kişi Kartım", "Kartvizitim"], &["My Card", "My Contact Card"], "contact://show?ref=me"),
    ],
};
