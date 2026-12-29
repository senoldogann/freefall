//! Fitness.

use super::{App, page};

pub const FITNESS: App = App {
    bundle_id: "com.apple.Fitness",
    pages: &[
        page(&["Aktivite Halkaları", "Aktivite Halkalarım", "Halkalarım", "Aktivitelerim"], &["Activity Rings", "My Rings", "My Activity"], "fitnessapp://activity/"),
        page(&["Antrenman Geçmişi", "Antrenman Geçmişim", "Antrenmanlarım"], &["Workout History", "My Workouts"], "fitnessapp://history/workouts/"),
        page(&["Ödüller", "Ödüllerim", "Fitness Ödüllerim"], &["Awards", "My Awards"], "fitnessapp://awards/"),
        page(&["Eğilimler", "Eğilimlerim"], &["Trends", "My Trends"], "fitnessapp://trends/"),
    ],
};
