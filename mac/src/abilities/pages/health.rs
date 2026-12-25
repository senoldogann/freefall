//! Sağlık.

use super::{App, page};

pub const HEALTH: App = App {
    bundle_id: "com.apple.Health",
    pages: &[
        page(&["Adım Sayısı", "Adım Sayım", "Adımlarım"], "x-apple-health://SampleType/HKQuantityTypeIdentifierStepCount"),
        page(&["Uyku Verileri", "Uyku Verilerim", "Uyku Düzenim"], "x-apple-health://CategoryType/HKDisplayCategoryIdentifierSleep"),
        page(&["Kalp Verileri", "Kalp Verilerim", "Nabız Geçmişim"], "x-apple-health://CategoryType/HKDisplayCategoryIdentifierHeart"),
        page(&["Çıktığım Katlar"], "x-apple-health://SampleType/HKQuantityTypeIdentifierFlightsClimbed"),
        page(&["İlaçlar", "İlaçlarım"], "x-apple-health://MedicationsHealthAppPluginBundle.healthplugin"),
    ],
};
