//! Fotoğraflar: the albums that iOS keeps by itself.

use super::{App, page};

pub const PHOTOS: App = App {
    bundle_id: "com.apple.mobileslideshow",
    pages: &[
        page(&["Ekran Resimleri", "Ekran Resimlerim", "Ekran Görüntüleri", "Ekran Görüntülerim"], "photos://album?name=screenshots"),
        page(&["Ekran Kayıtları", "Ekran Kayıtlarım"], "photos://album?name=screenrecordings"),
        page(&["Videolarım", "Çektiğim Videolar"], "photos://album?name=videos"),
        page(&["Selfieler", "Selfielerim", "Özçekimlerim"], "photos://album?name=selfies"),
        page(&["Favori Fotoğraflar", "Favori Fotoğraflarım"], "photos://album?name=favorites"),
        page(&["Silinen Fotoğraflar", "Sildiğim Fotoğraflar"], "photos://album?name=recently-deleted"),
        page(&["Yinelenen Fotoğraflar", "Tekrarlanan Fotoğraflar", "Aynı Fotoğraflar"], "photos://album?name=duplicates"),
        page(&["Panoramalar", "Panoramalarım"], "photos://album?name=panoramas"),
        page(&["Ağır Çekim Videolar", "Ağır Çekimler"], "photos://album?name=slomo"),
        page(&["Kişiler ve Evcil Hayvanlar", "Kişiler Albümü"], "photos://people"),
        page(&["Fotoğraf Haritası"], "photos://places"),
        page(&["Son Fotoğraf"], "photos://lastasset"),
        page(&["Tüm Fotoğraflar", "Fotoğraf Arşivi"], "photos://allphotos"),
    ],
};
