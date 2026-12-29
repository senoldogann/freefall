//! Telefon.

use super::{App, page};

pub const PHONE: App = App {
    bundle_id: "com.apple.mobilephone",
    pages: &[
        page(&["Son Aramalar", "Arama Geçmişi", "Arama Geçmişim", "Cevapsız Aramalar", "Cevapsız Aramalarım"], &["Recent Calls", "Recents", "Call History", "Missed Calls"], "mobilephone-recents://"),
        page(&["Rehber", "Rehberim", "Telefon Rehberi"], &["Phone Contacts", "Phone Book"], "mobilephone-contacts://"),
    ],
};
