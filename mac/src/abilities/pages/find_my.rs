//! Bul.

use super::{App, page};

pub const FIND_MY: App = App {
    bundle_id: "com.apple.findmy",
    pages: &[
        page(&["Aygıtlarım", "Cihazlarım"], "findmy://devices"),
        page(&["Nesnelerim", "Eşyalarım"], "findmy://items/"),
    ],
};
