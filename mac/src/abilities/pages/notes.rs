//! Notlar.

use super::{App, page};

pub const NOTES: App = App {
    bundle_id: "com.apple.mobilenotes",
    // "mobilenotes://newNote" shows a page with nothing but "Tamam" on it (three times of three, iOS 27.2)
    pages: &[page(&["Hızlı Not"], &["Quick Note"], "mobilenotes://quicknote?showList=0")],
};
