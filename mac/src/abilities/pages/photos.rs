//! Fotoğraflar: the albums that iOS keeps by itself.

use super::{App, page};

pub const PHOTOS: App = App {
    bundle_id: "com.apple.mobileslideshow",
    pages: &[
        page(&["Ekran Resimleri", "Ekran Resimlerim", "Ekran Görüntüleri", "Ekran Görüntülerim"], &["Screenshots", "My Screenshots"], "photos://album?name=screenshots"),
        page(&["Ekran Kayıtları", "Ekran Kayıtlarım"], &["Screen Recordings"], "photos://album?name=screenrecordings"),
        page(&["Videolarım", "Çektiğim Videolar"], &["My Videos"], "photos://album?name=videos"),
        page(&["Selfieler", "Selfielerim", "Özçekimlerim"], &["Selfies"], "photos://album?name=selfies"),
        page(&["Favori Fotoğraflar", "Favori Fotoğraflarım"], &["Favorite Photos"], "photos://album?name=favorites"),
        page(&["Silinen Fotoğraflar", "Sildiğim Fotoğraflar"], &["Recently Deleted", "Deleted Photos"], "photos://album?name=recently-deleted"),
        page(&["Yinelenen Fotoğraflar", "Tekrarlanan Fotoğraflar", "Aynı Fotoğraflar"], &["Duplicate Photos", "Duplicates"], "photos://album?name=duplicates"),
        page(&["Panoramalar", "Panoramalarım"], &["Panoramas"], "photos://album?name=panoramas"),
        page(&["Ağır Çekim Videolar", "Ağır Çekimler"], &["Slo-mo Videos", "Slo-mo"], "photos://album?name=slomo"),
        page(&["Kişiler ve Evcil Hayvanlar", "Kişiler Albümü"], &["People & Pets"], "photos://people"),
        page(&["Fotoğraf Haritası"], &["Photo Map"], "photos://places"),
        page(&["Son Fotoğraf"], &["Last Photo", "Latest Photo"], "photos://lastasset"),
        page(&["Tüm Fotoğraflar", "Fotoğraf Arşivi"], &["All Photos"], "photos://allphotos"),
    ],
};
