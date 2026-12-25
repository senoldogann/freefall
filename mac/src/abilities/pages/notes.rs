//! Notlar.

use super::{App, page};

pub const NOTES: App = App {
    bundle_id: "com.apple.mobilenotes",
    pages: &[
        page(&["Yeni Not"], "mobilenotes://newNote"),
        page(&["Hızlı Not"], "mobilenotes://quicknote?showList=0"),
    ],
};
