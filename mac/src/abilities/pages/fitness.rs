//! Fitness.

use super::{App, page};

pub const FITNESS: App = App {
    bundle_id: "com.apple.Fitness",
    pages: &[
        page(&["Aktivite Halkaları", "Aktivite Halkalarım", "Halkalarım", "Aktivitelerim"], "fitnessapp://activity/"),
        page(&["Antrenman Geçmişi", "Antrenman Geçmişim", "Antrenmanlarım"], "fitnessapp://history/workouts/"),
        page(&["Ödüller", "Ödüllerim", "Fitness Ödüllerim"], "fitnessapp://awards/"),
        page(&["Eğilimler", "Eğilimlerim"], "fitnessapp://trends/"),
    ],
};
