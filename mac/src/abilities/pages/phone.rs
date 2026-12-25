//! Telefon.

use super::{App, page};

pub const PHONE: App = App {
    bundle_id: "com.apple.mobilephone",
    pages: &[
        page(&["Son Aramalar", "Arama Geçmişi", "Arama Geçmişim", "Cevapsız Aramalar", "Cevapsız Aramalarım"], "mobilephone-recents://"),
        page(&["Rehber", "Rehberim", "Telefon Rehberi"], "mobilephone-contacts://"),
    ],
};
