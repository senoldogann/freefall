//! Bul.

use super::{App, page};

pub const FIND_MY: App = App {
    bundle_id: "com.apple.findmy",
    pages: &[
        page(&["Aygıtlarım", "Cihazlarım"], &["My Devices"], "findmy://devices"),
        page(&["Nesnelerim", "Eşyalarım"], &["My Items"], "findmy://items/"),
    ],
};
