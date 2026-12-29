//! Sağlık.

use super::{App, page};

pub const HEALTH: App = App {
    bundle_id: "com.apple.Health",
    pages: &[
        page(&["Adım Sayısı", "Adım Sayım", "Adımlarım"], &["Step Count", "Steps", "My Steps"], "x-apple-health://SampleType/HKQuantityTypeIdentifierStepCount"),
        page(&["Uyku Verileri", "Uyku Verilerim", "Uyku Düzenim"], &["Sleep Data", "My Sleep"], "x-apple-health://CategoryType/HKDisplayCategoryIdentifierSleep"),
        page(&["Kalp Verileri", "Kalp Verilerim", "Nabız Geçmişim"], &["Heart Data", "Heart Rate"], "x-apple-health://CategoryType/HKDisplayCategoryIdentifierHeart"),
        page(&["Çıktığım Katlar"], &["Flights Climbed"], "x-apple-health://SampleType/HKQuantityTypeIdentifierFlightsClimbed"),
        page(&["İlaçlar", "İlaçlarım"], &["Medications", "My Medications"], "x-apple-health://MedicationsHealthAppPluginBundle.healthplugin"),
    ],
};
