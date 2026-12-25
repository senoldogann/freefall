//! How people say the same thing again, and what only sounds like it. A habit that takes one request for another acts on the
//! owner's phone, so a sentence nobody is sure about has to be thought about.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use freefall::agent::{Agent, Outcome, Report, Task};
use freefall::brain::BrainError;
use freefall::consent::Consent;
use freefall::core::fact::Name;
use freefall::core::guard::{Limits, Mode};
use freefall::core::habit::{self, Habit};
use freefall::core::job::Job;
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Keep, Plans, StoreError};
use jiff::civil::DateTime;
use phone::{Fate, World, catalog};
use tokio::sync::watch;

/// What was learned once, what is the same with these stars in it, and what is another request.
struct Lesson {
    pattern: &'static str,
    lines: &'static [&'static str],
    known: &'static [(&'static str, &'static [&'static str])],
    others: &'static [&'static str],
}

const LESSONS: [Lesson; 53] = [
    Lesson {
        pattern: "Karanlık modu aç",
        lines: &["tap \"Tamam\""],
        known: &[("Karanlık modu açar mısın", &[]), ("Karanlık modu açabilir misin", &[]), ("Lütfen karanlık modu aç", &[]), ("Karanlık modu açar mısın lütfen", &[]), ("Bana karanlık modu aç", &[])],
        others: &[
            "Karanlık modu açma", "Karanlık modu açmaz mısın", "Karanlık modu açmasana", "Karanlık modu sakın açma lütfen", "Karanlık modu açmayı unutma", "Karanlık modu açmana gerek yok",
            "Karanlık mod açık mı", "Karanlık modu ne zaman açtım", "Karanlık modu açtın mı", "Karanlık modu açsam pil az mı gider", "Karanlık modu açabilir miyim", "Karanlık modu nasıl açarım",
            "Karanlık modu aç ve sesi kıs", "Karanlık modu aç sonra parlaklığı düşür", "Karanlık modu açar mısın bir de sesi kısar mısın", "Nota karanlık modu aç yaz", "Ali'ye karanlık modu aç de",
            "Karanlık modu açar mı", "Karanlık modu açar", "Karanlık modu açabilir", "Karanlık modu açabilir mi", "Karanlık modu açmış mısın", "Karanlık modu açacak mısın",
            "Karanlık modu açıyor musun",
        ],
    },
    Lesson {
        pattern: "Bluetooth'u kapat",
        lines: &["tap \"Tamam\""],
        known: &[("Bluetoothu kapat", &[]), ("Bluetooth'u kapatır mısın", &[])],
        others: &["Bluetooth'u kapatma", "Bluetooth'u aç", "Bluetooth'u kapatır gibi yapma", "Bluetooth'u kapattın mı", "Bluetooth'u neden kapattın"],
    },
    Lesson {
        pattern: "Annemi ara",
        lines: &["tap \"Tamam\""],
        known: &[("Annemi arar mısın", &[]), ("Annemi arayabilir misin", &[])],
        others: &[
            "Babamı ara", "Anneannemi ara", "Annemin doktorunu ara", "Annemi değil babamı ara", "Annem aradı mı", "Annemi en son ne zaman aradım", "Annemi arasam mı", "Ali'ye annemi ara yaz",
            "Bana annemi ara diye hatırlat",
        ],
    },
    Lesson {
        pattern: "Son notu sil",
        lines: &["tap \"Tamam\""],
        known: &[("Son notu siler misin", &[])],
        others: &[
            "Son notu silmeyin", "Son notu silme lütfen", "Son notu sildin mi", "Ayşe'ye son notu sil yazar mısın", "Son notu silebilir miyim", "Son notu silmeyebilir misin",
            "Son notu siler misin yoksa kalsın mı", "Son notu silmemi ister misin",
        ],
    },
    Lesson { pattern: "Notlar'ı aç", lines: &["tap \"Tamam\""], known: &[("Notları aç", &[])], others: &["Sesli Notlar'ı aç", "Notlar'ı kapat"] },
    Lesson { pattern: "Spotify'ı aç", lines: &["tap \"Tamam\""], known: &[("Spotifyı açar mısın", &[])], others: &["Spotify'ı sil"] },
    Lesson {
        pattern: "Saat 7'ye alarm kur",
        lines: &["tap \"Tamam\""],
        known: &[("Saat 7'ye alarm kurar mısın", &[])],
        others: &["Saat 8'e alarm kur", "Saat 7 buçuğa alarm kur", "Yarın saat 7'ye alarm kurar mısın", "Saat 17'ye alarm kur"],
    },
    Lesson {
        pattern: "App Store'da * sayfasını aç",
        lines: &["find \"App Store\" \"*1\"", "tap \"*1\""],
        known: &[
            ("App Store'da Netflix sayfasını açar mısın", &["Netflix"]), ("App Storeda Netflix sayfasını aç", &["Netflix"]), ("Lütfen App Store'da Netflix sayfasını aç", &["Netflix"]),
            ("App Store'da Microsoft Outlook sayfasını açabilir misin", &["Microsoft Outlook"]),
        ],
        others: &[
            "App Store'da Netflix sayfasını açma", "App Store'da Netflix sayfasını açtın mı", "App Store'da kaç sayfa var", "App Store'da Netflix sayfasını aç ve Spotify sayfasını aç",
            "App Store'da Netflix sayfasını kapat ve Spotify sayfasını aç", "App Store'da Netflix'i ara sonra da indirme sayfasını aç", "App Storedan Netflix'i sil",
            "App Store'da Netflix sayfasını açabilir miydin",
        ],
    },
    Lesson {
        pattern: "YouTube'da * ara",
        lines: &["find \"YouTube\" \"*1\""],
        known: &[
            ("YouTube'da Barış Manço arar mısın", &["Barış Manço"]), ("Youtubeda Barış Manço ara", &["Barış Manço"]), ("YouTube'da Leyla ile Mecnun ara", &["Leyla ile Mecnun"]),
            ("YouTube'da evde ekmek nasıl yapılır ekşi mayalı kolay tarif ara", &["evde ekmek nasıl yapılır ekşi mayalı kolay tarif"]),
        ],
        others: &[
            "YouTube'da Barış Manço ara ve annemi ara", "YouTube'da videoyu durdur ve Barış Manço ara", "YouTube'da Tarkan ara ilk videoyu aç sonra Sezen Aksu ara",
            "Ali'ye YouTube'da Tarkan ara yaz", "YouTube'da ara", "YouTube'da abone ol ve Tarkan ara", "YouTube'da Tarkan ara ilk videoyu aç Sezen Aksu ara",
            "YouTube'da geçen hafta izlediğim videoyu bul Tarkan şarkısı ara", "YouTube'da yeni liste hazırla içine birkaç Tarkan şarkısı ara",
            "youtubeda sesi düşür yeni çıkan tarkan şarkısı ara", "youtubeda geri sar videoyu büyüt başka tarkan şarkısı ara", "youtubeda videoyu yavaşlat yeni çıkan tarkan şarkısı ara",
            "youtubeda az önce açtığın videonun devamını ara", "YouTube'da Tarkan yanlış oldu Sezen Aksu şarkıları ara", "YouTube'da bu videoyu ara",
            "YouTube'da reklam bitince yeni çıkan Tarkan şarkısı ara", "YouTube'da en son hangi şarkıyı aradım bir daha ara mısın", "YouTube'da videoyu tam ekran izlerken yorum ara",
        ],
    },
    Lesson {
        pattern: "Safari'de *'yi ara",
        lines: &["find \"Safari\" \"*1\""],
        known: &[("Safari'de Ayasofya'yı arar mısın", &["Ayasofya"]), ("Safaride Ayasofya'yı ara", &["Ayasofya"]), ("Safari'de Topkapı Sarayı'nı arar mısın", &["Topkapı Sarayı"])],
        others: &[
            "Safari'de sekmeleri kapat ve Ayasofya'yı ara", "Safari'de arar mısın", "Safari'de yeni sekmede haberleri oku bir de hava durumunu ara",
            "Safari'de açık olan bütün sekmeleri kapatıp yeni sekmede havayı ara", "Safari'de Ayasofya'yı arayabilir miyim", "Safari'de Ayasofya'yı aramaz mısın",
            "Safari'de bu sayfada geçen telefon numarasını ara", "Safari'de okuduğum son sayfadaki yazarın kitaplarını ara",
            "Safari'de sekmeler arasında açık kalan havayı ara", "Safari'de önceki aramamda çıkan ikinci siteyi ara", "Safari'de geçen haftaki sayfayı tekrar gözden geçirip ara",
        ],
    },
    Lesson {
        pattern: "Haritalar'da *'yi göster",
        lines: &["find \"Harita\" \"*1\""],
        known: &[
            ("Haritalar'da Galata Kulesi'ni gösterir misin", &["Galata Kulesi"]), ("Haritalarda Galata Kulesi'ni göster", &["Galata Kulesi"]),
            ("Haritalar'da Galata Kulesi'ni gösterebilir misin lütfen", &["Galata Kulesi"]),
        ],
        others: &["Haritalar'da eve yol tarifi al ve trafiği göster", "Haritalar'da Galata Kulesi'ni gösterme", "Haritalar'dan Galata Kulesi'ni sil", "Haritalar'da Galata Kulesi'ni göstermişsin"],
    },
    Lesson {
        pattern: "Spotify'da * çal",
        lines: &["find \"Spotify\" \"*1\"", "tap \"Oynat\""],
        known: &[("Spotify'da Sezen Aksu çalar mısın", &["Sezen Aksu"]), ("Spotifyda Sezen Aksu çal", &["Sezen Aksu"])],
        others: &["Spotify'da çalar mısın", "Spotify'da ne çalıyor", "Spotify'da bir şey çal", "Spotify'da sevdiğim şarkıları çal"],
    },
    Lesson {
        pattern: "WhatsApp'tan *'ye * yaz",
        lines: &["open \"WhatsApp\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""],
        known: &[
            ("Whatsapptan Ali'ye geç kalacağım yaz", &["Ali", "geç kalacağım"]), ("WhatsApp'tan Ali'ye yoldayım on dakikaya oradayım yaz", &["Ali", "yoldayım on dakikaya oradayım"]),
            ("WhatsApp'tan Ali'ye gelir misin yaz", &["Ali", "gelir misin"]),
            // what is dictated stays as it was said
            ("WhatsApp'tan anneme şimdi çıktım canım yaz", &["Fatma Hanım", "şimdi çıktım canım"]), ("Lütfen WhatsApp'tan Ali'ye bana dön yaz", &["Ali", "bana dön"]),
            ("WhatsApp'tan Ali'ye bir şey soracağım yaz lütfen", &["Ali", "bir şey soracağım"]),
            // names without an apostrophe
            ("whatsapptan aliye geldim yaz", &["ali", "geldim"]), ("whatsapptan cana maç kaçta yaz", &["can", "maç kaçta"]), ("whatsapptan hasana geldim yaz", &["hasan", "geldim"]),
            ("whatsapptan aliye hanıma teşekkürler yaz", &["aliye hanım", "teşekkürler"]),
            ("whatsapptan fatma teyzeye geliyorum yaz", &["fatma teyze", "geliyorum"]), ("whatsapptan mustafa abiye tamam yaz", &["mustafa abi", "tamam"]),
            ("whatsapptan suna ablaya günaydın yaz", &["suna abla", "günaydın"]), ("whatsapptan seda hocaya tamam yaz", &["seda hoca", "tamam"]),
            ("whatsapptan emine yengeye geldik yaz", &["emine yenge", "geldik"]), ("whatsapptan aile grubuna iyi bayramlar yaz", &["aile grubu", "iyi bayramlar"]),
            ("whatsapptan ayşe teyzeme geliyorum yaz", &["ayşe teyzem", "geliyorum"]), ("whatsapptan hasan ustaya geldim yaz", &["hasan usta", "geldim"]),
            ("WhatsApp'tan Ayşe Teyze'ye tamam yaz", &["Ayşe Teyze", "tamam"]), ("whatsapptan ali rızaya geldim yaz", &["ali rıza", "geldim"]),
            // "anneme" ends where it ends, whatever comes then
            ("WhatsApp'tan anneme akşama geliyorum yaz", &["Fatma Hanım", "akşama geliyorum"]), ("WhatsApp'tan kardeşime Ankara'ya gidiyorum yaz", &["kardeşim", "Ankara'ya gidiyorum"]),
            ("WhatsApp'tan aşkıma eve geliyorum yaz", &["aşkım", "eve geliyorum"]),
        ],
        others: &[
            "WhatsApp'tan Ali'ye geliyorum yaz ve Ayşe'ye de gelmiyorum yaz", "WhatsApp'tan Ali'ye geliyorum yaz sonra Ayşe'yi ara", "WhatsApp'tan çık ve Notlar'a süt yaz",
            "WhatsApp'tan Ali'ye yazma", "WhatsApp'tan Ali'ye ne yazdım", "WhatsApp'tan Ali'ye geliyorum yazmıştın onu sil", "WhatsApp'tan Ali'ye gir ve merhaba yaz",
            "WhatsApp'tan Ali'ye geliyorum ve anneme bekle yaz", "WhatsApp'tan Ali ve Ayşe'ye geliyorum yaz", "WhatsApp'tan Ali'ye ve Ayşe'ye geliyorum yaz",
            "WhatsApp'tan Ali'ye geliyorum yazma sonra geldim yaz", "WhatsApp'tan Ali'ye geliyorum yazmıştın ama silip tekrar yaz", "WhatsApp'tan Ali'ye geliyorum yaz ama Ayşe'ye söyleme yaz",
            "WhatsApp'tan Ali'ye fotoğrafı gönderdikten sonra merhaba yaz", "WhatsApp'tan Ali'ye mesajı ilettikten sonra tamam yaz", "WhatsApp'tan Ali'ye sesli mesaj bırak ve geliyorum yaz",
            "WhatsApp'tan Ali'ye konumumu gönder ve buradayım yaz", "WhatsApp'tan Ali'ye bir saat sonra geldim yaz", "WhatsApp'tan Ali'ye toplantı bitince ve ancak o zaman çıktım yaz sonra kapat",
            "WhatsApp'tan Ali'ye bekle ve geliyorum yaz", "WhatsApp'tan Ali'ye son mesajını beğen ve teşekkürler yaz", "WhatsApp'tan Ali'ye geliyorum ve Ayşe'ye gidiyorum yaz",
            "WhatsApp'tan Ali'ye geliyorum yazar mısın ve Ayşe'ye de yaz", "Telegramdan Ali'ye geliyorum yaz", "WhatsApp'ta Ali'ye geliyorum yazıyor mu", "WhatsApp'tan gruba katıl ve merhaba yaz",
            "WhatsApp'tan Ali'ye fotoğraf çek ve bak yaz", "WhatsApp'tan Ali'ye geliyorum ve Ayşeye gelmiyorum yaz", "WhatsApp'tan Ali'ye fotoğraf attım ve altına güzel yaz",
            // asks for a text, or says what it is about
            "WhatsApp'tan Ali'ye geç kalacağım yazar mısın", "WhatsApp'tan Ali'ye geç kalacağımı yazar mısın", "WhatsApp'tan Ali'ye geç kalacağımı yaz", "WhatsApp'tan Ali'ye yarın gelemeyeceğimi yaz",
            "WhatsApp'tan Ali'ye güzel bir doğum günü mesajı yazar mısın", "WhatsApp'tan Ali'ye güzel bir doğum günü mesajı yaz", "WhatsApp'tan Ali'ye özür dileyen kısa bir mesaj yaz",
            "WhatsApp'tan Ali'ye bir şey yazar mısın", "WhatsApp'tan Ali'ye bir şeyler yaz", "WhatsApp'tan Ali'ye mesaj yaz", "WhatsApp'tan Ali'ye müsait mi diye yaz", "WhatsApp'tan Ali'ye bunu yaz",
            "WhatsApp'tan Ali'ye evin adresini yaz", "WhatsApp'tan Ali'ye saat kaçta buluşacağımızı yaz", "WhatsApp'tan Ali'ye iyi olduğumu yaz", "WhatsApp'tan Ali'ye bana yarın sekizde yazar mısın",
            "WhatsApp'tan Ali'ye yarın sabah günaydın yazar mısın", "WhatsApp'tan Ali'ye geliyorum Burak'a gelmiyorum yazar mısın", "WhatsApp'tan Ali'ye eve gidince vardım yazar mısın", "WhatsApp'tan Ali'ye lütfen yaz",
            // whom does he mean?
            "whatsapptan annemle babama geliyorum yaz", "WhatsApp'tan anneme babama geliyorum yaz", "whatsapptan buse kayaya geliyorum yaz", "WhatsApp'tan ahmete Selin'e geldim yaz", "whatsapptan aliye Ankara'ya gidiyorum yaz",
            // takes it back
            "WhatsApp'tan Ali'ye geliyorum yo gelmiyorum yaz", "WhatsApp'tan Ali'ye geliyorum vazgeçtim gelmiyorum yaz", "WhatsApp'tan aliye yani veliye geldim yaz", "WhatsApp'tan aliye dur veliye geldim yaz",
        ],
    },
    Lesson {
        pattern: "*'ye selam gönder",
        lines: &["open \"WhatsApp\"", "tap \"*1\"", "type \"Mesaj\" \"selam\"", "tap \"Gönder\""],
        known: &[("Mehmet'e selam gönderir misin", &["Mehmet"]), ("Anneme selam gönder", &["Fatma Hanım"]), ("Kadir Bey'e selam gönder", &["Kadir Bey"]), ("Eyüp Usta'ya selam gönderebilir misin", &["Eyüp Usta"]), ("mehmete selam gönder", &["mehmet"])],
        // done at once and for the last part only
        others: &[
            "Yarın Mehmet'e selam gönderir misin", "Eve varınca anneme selam gönderir misin", "Telefonu sessize al Mehmet'e selam gönderir misin", "Işığı söndür anneme selam gönderir misin", "Akşama Ayşe'ye selam gönder",
            "Saat sekizde Ali'ye selam gönder", "Toplantıdan çıkınca Mehmet'e selam gönder", "Pazartesi Mehmet'e selam gönder", "Birazdan Mehmet'e selam gönder", "Aliye yaz veliye selam gönder",
        ],
    },
    Lesson {
        pattern: "*'yi ara",
        lines: &["open \"Telefon\"", "tap \"*1\""],
        known: &[("Annemi arar mısın", &["Fatma Hanım"]), ("Mehmet'i ara", &["Mehmet"]), ("fatma teyzeyi ara", &["fatma teyze"])],
        others: &[
            "Akşam Ali'yi arar mısın", "Yarın annemi arar mısın", "Eve gidince annemi arar mısın", "Yarın sabah Can'ı arar mısın", "Toplantıdan çıkınca Mehmet'i arar mısın", "Uyanınca annemi arar mısın", "aliyi yani veliyi ara",
            "aliyi boşver veliyi ara", "Telefonu sessize al Ali'yi arar mısın", "Annemin doktorunu arar mısın", "Beni arar mısın", "Şunu ara", "Kimi arayabilir misin", "Onu geri ara", "Son arayanı ara",
            "Az önce arayan numarayı arar mısın", "Aliye söyle beni arasın", "Aliye söyle beni ara",
        ],
    },
    Lesson {
        pattern: "Mail'de * ara sil",
        lines: &["find \"Mail\" \"*1\"", "tap \"Düzenle\"", "tap \"Tümünü Seç\"", "tap \"Sil\""],
        known: &[("Mailde fatura ara sil", &["fatura"])],
        others: &["mailde patrondan gelenler hariç bütün eski mesajları ara sil", "mailde bu sabah gelen uzun ve gereksiz reklamları ara sil", "mailde şirketten gelen eski uzun reklam mesajları ara sil"],
    },
    Lesson {
        pattern: "*'i aç",
        lines: &["open \"*1\""],
        known: &[("Kur Takip'i aç", &["Kur Takip"]), ("Al Jazeera'yı aç", &["Al Jazeera"]), ("Sabah'ı aç", &["Sabah"]), ("Google Haritalar'ı açar mısın", &["Google Haritalar"])],
        others: &["Yarın Spotify'ı aç", "Sesi kıs Spotify'ı aç"],
    },
    Lesson {
        pattern: "Notlar'a * yaz",
        lines: &["open \"Notlar\"", "type \"Metin\" \"*1\""],
        known: &[("Notlar'a süt yumurta peynir yaz", &["süt yumurta peynir"]), ("Notlara süt yaz", &["süt"])],
        others: &[
            "Notlar'a süt yaz ama kaydetme", "Notlar'a gir ve alışveriş listesi yaz", "Notlar'a süt yazar mısın sonra bir de ekmek yaz", "Notlar'a süt yaz ve sonuna bugün yaz",
            "Notlar'a süt yaz ama başlık olarak liste yaz", "Notlar'a yeni klasör oluştur ve alışveriş yaz", "Notlar'a gir ilk notu aç ve süt yaz", "Notlar'a eski listeyi temizle ve süt yaz",
            "Notlar'a süt yazma ve ekmek yaz", "Notlar'a bağlan ve süt yaz", "Notlar'a eski notu unut ve süt yaz", "Notlar'a süt ve WhatsApptan Aliye geliyorum yaz",
        ],
    },
    Lesson {
        pattern: "Notlar'dan * notunu sil",
        lines: &["find \"Notlar\" \"*1\"", "tap \"*1\"", "tap \"Notu Sil\""],
        known: &[("Notlar'dan alışveriş notunu siler misin", &["alışveriş"]), ("Notlardan alışveriş notunu sil", &["alışveriş"])],
        others: &[
            "Notlar'dan bütün notunu sil", "Notlar'dan ikinci notunu sil", "Notlar'dan son yazdığım notunu sil", "Notlar'dan alışveriş notunu silme", "Notlar'dan alışveriş notunu aç ve deneme notunu sil", "Notlar'dan alışveriş notunu sil deneme notunu silme",
            "Notlardan alışveriş notunu silmeyi unutma", "Notlar'dan alışveriş ve deneme notunu sil",
        ],
    },
    Lesson { pattern: "Ayarlar'da pil sayfasını aç", lines: &["tap \"Tamam\""], known: &[("Ayarlarda pil sayfasını açar mısın", &[])], others: &["Ayarlar'da pil yüzdesini aç"] },
    Lesson { pattern: "Hesap Makinesi'ni aç", lines: &["tap \"Tamam\""], known: &[("Hesap makinesini açar mısın", &[])], others: &[] },
    Lesson { pattern: "Ayşe'yi ara", lines: &["tap \"Tamam\""], known: &[], others: &["Ayşegül'ü ara"] },
    Lesson { pattern: "Ali'yi ara", lines: &["tap \"Tamam\""], known: &[], others: &["Alican'ı ara", "Ali Rıza'yı arar mısın", "Aliye'yi ara", "Aliyi arama"] },
    Lesson { pattern: "WhatsApp'ta Ali'nin sohbetini aç", lines: &["tap \"Tamam\""], known: &[], others: &["WhatsApp'ta Aliye'nin sohbetini aç", "WhatsApp'ta Veli'nin sohbetini açar mısın"] },
    Lesson { pattern: "Anneme geldim yaz", lines: &["tap \"Tamam\""], known: &[], others: &["Babama geldim yaz", "Kardeşime geldim yazar mısın"] },
    Lesson { pattern: "Eşime konumumu gönder", lines: &["tap \"Tamam\""], known: &[], others: &["Patronuma konumumu gönder", "Eşimin kardeşine konumumu gönder"] },
    Lesson { pattern: "Yarınki toplantılarımı göster", lines: &["tap \"Tamam\""], known: &[], others: &["Dünkü toplantılarımı göster", "Bugünkü toplantılarımı gösterir misin"] },
    Lesson { pattern: "5 dakikalık sayaç kur", lines: &["tap \"Tamam\""], known: &[], others: &["15 dakikalık sayaç kur", "5 saatlik sayaç kurar mısın"] },
    Lesson { pattern: "Sesi yüzde 50 yap", lines: &["tap \"Tamam\""], known: &[], others: &["Sesi yüzde 5 yap", "Sesi yüzde 80 yapar mısın"] },
    Lesson { pattern: "Akşam 9'da Rahatsız Etme'yi aç", lines: &["tap \"Tamam\""], known: &[], others: &["Akşam 10'da Rahatsız Etme'yi aç"] },
    Lesson { pattern: "Wi-Fi'yi aç", lines: &["tap \"Tamam\""], known: &[], others: &["Wi-Fi'yi açma", "Wi-Fi açık mı"] },
    Lesson { pattern: "Alarmı sil", lines: &["tap \"Tamam\""], known: &[], others: &["Alarmı silme"] },
    Lesson { pattern: "*'yi ara", lines: &["open \"Telefon\"", "tap \"*1\""], known: &[], others: &["Annemi arama", "Işıkları kapat ve annemi ara", "Ali'ye annemi ara yaz", "Lütfü'yü arama"] },
    Lesson { pattern: "Alarmı kapat", lines: &["tap \"Tamam\""], known: &[], others: &["Alarmı kapatmış mıydım"] },
    Lesson { pattern: "Uçak modunu aç", lines: &["tap \"Tamam\""], known: &[], others: &["Uçak modunu açınca ne olur"] },
    Lesson { pattern: "Harita'yı aç", lines: &["tap \"Tamam\""], known: &[], others: &["Yandex Harita'yı aç"] },
    Lesson { pattern: "YouTube'u aç", lines: &["tap \"Tamam\""], known: &[], others: &["YouTube Music'i aç", "YouTube Kids'i açar mısın"] },
    Lesson { pattern: "Mesajlar'ı aç", lines: &["tap \"Tamam\""], known: &[], others: &["Mesajları sil"] },
    Lesson { pattern: "Takvim'i aç", lines: &["tap \"Tamam\""], known: &[], others: &["Takvimdeki toplantıyı aç"] },
    Lesson { pattern: "Işıkları aç", lines: &["tap \"Tamam\""], known: &[], others: &["Işıklar'ı kapat"] },
    Lesson { pattern: "Kapıyı aç", lines: &["tap \"Tamam\""], known: &[], others: &["Kapağı aç"] },
    Lesson { pattern: "Mısın'ı ara", lines: &["tap \"Tamam\""], known: &[("Mısın'ı arar mısın", &[])], others: &["Mısır'ı ara", "Ara"] },
    Lesson { pattern: "Rehberde * ara", lines: &["find \"Kişiler\" \"*1\""], known: &[], others: &["Rehberde Can Mısın arama"] },
    Lesson { pattern: "Bir zahmet dizisini aç", lines: &["tap \"Tamam\""], known: &[], others: &["Diziyi aç"] },
    Lesson {
        pattern: "Son fotoğrafı sil",
        lines: &["tap \"Tamam\""],
        known: &[],
        others: &["Son fotoğrafları sil", "Son fotoğrafı paylaş", "Sondan bir önceki fotoğrafı sil", "Son fotoğrafı silmek istemiyorum", "Son fotoğrafı silsem mi"],
    },
    Lesson { pattern: "Mesajı gönder", lines: &["tap \"Tamam\""], known: &[], others: &["Mesajı gönderme", "Mesajı göndermeden önce oku", "Mesajı gönderdin mi"] },
    Lesson { pattern: "Anneme * yaz ve gönder", lines: &["type \"Mesaj\" \"*1\"", "tap \"Gönder\""], known: &[], others: &["Anneme geliyorum yaz ve gönderme", "Anneme geliyorum yaz ama gönderme"] },
    Lesson {
        pattern: "Karanlık modu açar mısın",
        lines: &["tap \"Tamam\""],
        known: &[("Karanlık modu aç", &[]), ("Karanlık modu açar mısın", &[])],
        others: &["Karanlık modu açma", "Karanlık modu açar", "Karanlık modu açmaz mısın"],
    },
    Lesson { pattern: "Ali'ye * yaz", lines: &["type \"Mesaj\" \"*1\"", "tap \"Gönder\""], known: &[], others: &["Aliye'ye geliyorum yaz", "Aliden geliyorum yaz"] },
    Lesson { pattern: "Eda'yı ara", lines: &["tap \"Tamam\""], known: &[], others: &["Edanın annesini ara"] },
    Lesson { pattern: "Can'ı ara", lines: &["tap \"Tamam\""], known: &[], others: &["Caner'i arar mısın"] },
    Lesson {
        pattern: "Ali'ye mesaj at *",
        lines: &["type \"Mesaj\" \"*1\"", "tap \"Gönder\""],
        known: &[("Ali'ye mesaj at toplantı uzadı bekliyorum", &["toplantı uzadı bekliyorum"]), ("Ali'ye mesaj at gelir misin", &["gelir misin"])],
        others: &["Ali'ye mesaj at yemeği yaktım yazar mısın", "Ali'ye mesaj at geliyorum ve ekranı kapatır mısın", "Ali'ye mesaj at geliyorum ve anneme de"],
    },
    Lesson { pattern: "Ekrana * getir", lines: &["open \"Ayarlar\"", "done \"*1 geldi.\""], known: &[], others: &["Ekrana saat ve pil getir"] },
];

fn learned(pattern: &str, lines: &[&str]) -> [Habit; 1] {
    [Habit { pattern: pattern.into(), lines: lines.iter().map(|line| (*line).to_owned()).collect(), failed: 0, last: DateTime::default() }]
}

fn names() -> [Name; 1] {
    [Name { said: "annem".into(), means: "Fatma Hanım".into() }]
}

#[test]
fn a_request_is_known_in_other_words() {
    for Lesson { pattern, lines, known, .. } in &LESSONS {
        for (said, stars) in *known {
            let filled: Vec<String> = lines.iter().map(|line| stars.iter().enumerate().fold((*line).to_owned(), |line, (index, star)| line.replace(&format!("*{}", index + 1), star))).collect();
            assert_eq!(habit::recall(&learned(pattern, lines), said, &names()).map(|(_, lines)| lines), Some(filled), "{said}");
        }
    }
}

#[test]
fn what_only_sounds_like_it_is_another_request() {
    for Lesson { pattern, lines, others, .. } in &LESSONS {
        // dictation often leaves the apostrophes out
        for said in others.iter().flat_map(|said| [(*said).to_owned(), said.replace('\'', "")]) {
            assert_eq!(habit::recall(&learned(pattern, lines), &said, &names()), None, "{said}");
        }
    }
}

/// Says the same to everything, and keeps what it was asked.
struct Voice {
    lines: &'static [&'static str],
    at: usize,
    asked: Vec<String>,
}

impl Voice {
    fn new(lines: &'static [&'static str]) -> Self {
        Self { lines, at: 0, asked: Vec::new() }
    }
}

impl Mind for Voice {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.push(message.to_owned());
        self.at = 0;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.at += 1;
        Ok(self.lines.get(self.at - 1).map(|line| (*line).to_owned()))
    }
}

/// No job is kept here.
struct Nowhere;

impl Keep for Nowhere {
    fn all(&self) -> &[Job] {
        &[]
    }

    fn replace(&mut self, _jobs: Vec<Job>) -> Result<(), StoreError> {
        Ok(())
    }
}

async fn carry_out(world: &World, said: &str, known: Vec<String>, claude: &mut Voice, judge: &mut Voice) -> Report {
    let (fate, mut nowhere) = (Fate::new(&[]), Nowhere);
    let mut plans = Plans::load_from(&std::env::temp_dir().join("freefall-tests-without-plans"), &Seal::new(&[7; 32])).expect("no plans");
    let (_stop, stopped) = watch::channel(false);
    let task = Task {
        request: said, words: said, plans: &mut plans, facts: Vec::new(), is_following: false, known, limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(judge), owner: None }, book: Book::new(&mut nowhere, "a1", said, None), hands: None, stopped,
    };
    Agent::run(&mut world.phone(&fate), claude, &catalog(), task, None, &|_| {}).await.expect("the phone is there")
}

const MESSAGE: [&str; 6] = ["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"toplantı uzadı yoldayım\"", "tap \"Gönder\"", "expect \"toplantı uzadı yoldayım\"", "done \"Yazdım.\""];

/// Whether Claude says what to do or a habit does, the judge gets the same question, each time anew.
#[tokio::test(start_paused = true)]
async fn a_known_message_needs_the_same_consent_every_time() {
    let said = "Whatsapptan Ali'ye toplantı uzadı yoldayım yaz";
    let habit = learned("WhatsApp'tan *'ye * yaz", &["open \"WhatsApp\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\"", "expect \"*2\"", "done \"Yazdım.\""]);
    let known = || habit::recall(&habit, said, &[]).map(|(_, lines)| lines).expect("he said that before");
    let (mut claude, mut judge) = (Voice::new(&MESSAGE), Voice::new(&["asked"]));
    let thought = World::new();
    assert_eq!(carry_out(&thought, said, Vec::new(), &mut claude, &mut judge).await.thoughts, 1);
    let world = World::new();
    assert_eq!(carry_out(&world, said, known(), &mut claude, &mut judge).await.thoughts, 0);
    assert_eq!((world.facts(), judge.asked.len()), (thought.facts(), 2));
    assert_eq!(judge.asked[0], judge.asked[1]);
    carry_out(&world, said, known(), &mut claude, &mut judge).await;
    assert_eq!((world.count("mesaj: Ali: toplantı uzadı yoldayım"), judge.asked.len()), (2, 3));

    let (mut claude, mut judge, world) = (Voice::new(&["fail \"olmadı\""]), Voice::new(&["unasked"]), World::new());
    carry_out(&world, said, known(), &mut claude, &mut judge).await;
    assert_eq!((world.facts(), judge.asked.len()), (Vec::new(), 1));
}

/// Ways like these are learned when a press worked but the phone did not say so, and then it is not among the lines that did.
#[tokio::test(start_paused = true)]
async fn what_was_only_written_is_not_called_done() {
    let world = World::new();
    let known = ["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"toplantı uzadı\"", "expect \"toplantı uzadı\"", "done \"Yazdım.\""].map(str::to_owned);
    let (mut claude, mut judge) = (Voice::new(&["tap \"Gönder\"", "expect \"toplantı uzadı\"", "done \"Yazdım.\""]), Voice::new(&["asked"]));
    let report = carry_out(&world, "WhatsApp'tan Ali'ye toplantı uzadı yaz", known.to_vec(), &mut claude, &mut judge).await;
    assert_eq!((report.thoughts, world.count("mesaj: Ali: toplantı uzadı")), (1, 1));

    let world = World::new();
    let known = ["open \"Anımsatıcılar\"", "tap \"Yeni Anımsatıcı\"", "type \"Başlık\" \"süt al\"", "expect \"süt al\"", "done \"Ekledim.\""].map(str::to_owned);
    let (mut claude, mut judge) = (Voice::new(&["tap \"Ekle\"", "expect \"süt al\"", "done \"Ekledim.\""]), Voice::new(&["asked"]));
    let report = carry_out(&world, "Anımsatıcılar'a süt al ekle", known.to_vec(), &mut claude, &mut judge).await;
    assert_eq!((report.thoughts, world.count("süt al")), (1, 1));

    // a note keeps every letter, so nobody has to look
    let world = World::new();
    let known = ["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"süt al\"", "expect \"süt al\"", "done \"Yazdım.\""].map(str::to_owned);
    let (mut claude, mut judge) = (Voice::new(&["fail \"olmadı\""]), Voice::new(&["asked"]));
    let report = carry_out(&world, "Notlar'a süt al yaz", known.to_vec(), &mut claude, &mut judge).await;
    assert_eq!((report.thoughts, report.outcome), (0, Outcome::Done("Yazdım.".into())));
}
