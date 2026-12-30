//! What the phone does at once: which sentences ask for it without anybody thinking, what only sounds like it, and what comes
//! of it on the simulated phone.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use freefall::abilities;
use freefall::agent::Outcome;
use freefall::core::catalog::{App, Catalog};
use freefall::core::command::{Command, Place};
use freefall::core::guard::OWN;
use freefall::core::layout::Layout;
use freefall::language::Language;
use freefall::ports::Device;
use phone::request::{Team, carry_out, carry_out_on};
use phone::{Fate, HOME, Moment, Pace, World};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::Instant;

const NOTES: &str = "com.apple.mobilenotes";
const MAPS: &str = "com.apple.Maps";
const CHATS: &str = "net.whatsapp.WhatsApp";

fn installed() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app(CHATS, "WhatsApp"), app("com.spotify.client", "Spotify"), app(NOTES, "Notes"), app("com.apple.mobiletimer", "Clock"), app("com.apple.mobilephone", "Phone"), app("com.apple.Music", "Music"), app(MAPS, "Maps"), app("com.apple.mobileslideshow", "Photos"), app("com.apple.camera", "Camera"), app("com.apple.AppStore", "App Store"), app("com.apple.Health", "Health"), app("com.apple.Fitness", "Fitness"), app("com.burbn.instagram", "Instagram")])
}

const ASKED: [(&str, &[&str]); 149] = [
    ("Telefondaki uygulamaları kapat", &["close all"]),
    ("telefondaki tüm uygulamaları kapat", &["close all"]),
    ("Açık olan bütün uygulamaları kapatır mısın", &["close all"]),
    ("Arka planda çalışan uygulamaları kapat lütfen", &["close all"]),
    ("Şu an açık uygulamaların hepsini kapat", &["close all"]),
    ("Bütün uygulamaları kapatabilir misin", &["close all"]),
    ("WhatsApp dışındaki tüm uygulamaları kapat", &["close all but \"WhatsApp\""]),
    ("Spotify hariç bütün uygulamaları kapat", &["close all but \"Spotify\""]),
    ("WhatsApp'ı kapat", &["close \"WhatsApp\""]),
    ("whatsappı kapatır mısın", &["close \"whatsapp\""]),
    ("Spotify uygulamasını kapat", &["close \"Spotify\""]),
    ("Notları kapat", &["close \"Notlar\""]),
    ("Telefonu kilitle", &["lock"]),
    ("Ekranı kapatır mısın", &["lock"]),
    ("Ekran görüntüsü al", &["screenshot"]),
    ("Bir ekran görüntüsü çeker misin", &["screenshot"]),
    ("Bu ekranın görüntüsünü al", &["screenshot"]),
    ("Sesi aç", &["sound up"]),
    ("Sesi biraz daha aç", &["sound up"]),
    ("Telefonun sesini açar mısın", &["sound up"]),
    ("Sesi kıs", &["sound down"]),
    ("Sesi biraz kısar mısın", &["sound down"]),
    ("Sesi kapat", &["sound 0"]),
    ("Sesi sonuna kadar aç", &["sound 100"]),
    ("Sesi yüzde 40 yap", &["sound 40"]),
    ("Sesi %40 yap", &["sound %40"]),
    ("Sesi yüzde 70'e getir", &["sound 70"]),
    ("Sesi yarıya indir", &["sound 50"]),
    ("Parlaklığı artır", &["light up"]),
    ("Ekranın parlaklığını biraz artır", &["light up"]),
    ("Ekran parlaklığını düşür", &["light down"]),
    ("Parlaklığı yüzde 20 yap", &["light 20"]),
    ("Parlaklığı en aza indir", &["light 0"]),
    ("Müziği durdur", &["media pause"]),
    ("Müziği kapat", &["media pause"]),
    ("Çalan şarkıyı durdur", &["media pause"]),
    ("Müziği devam ettir", &["media play"]),
    ("Müziğe devam et", &["media play"]),
    ("Sonraki şarkı", &["media next"]),
    ("Bir sonraki şarkıya geç", &["media next"]),
    ("Şarkıyı geçer misin", &["media next"]),
    ("Önceki şarkıya dön", &["media previous"]),
    ("Karanlık modu aç", &["dark on"]),
    ("Karanlık moda geçer misin", &["dark on"]),
    ("Telefonu karanlık moda al", &["dark on"]),
    ("Karanlık modu kapat", &["dark off"]),
    ("Aydınlık moda geç", &["dark off"]),
    ("Denetim Merkezi'ni aç", &["show controls", "done \"Denetim Merkezi açık.\""]),
    ("Bildirimleri göster", &["show notifications", "done \"Bildirimlerin açık.\""]),
    ("Bildirimlerimi gösterir misin", &["show notifications", "done \"Bildirimlerin açık.\""]),
    ("Açık uygulamaları göster", &["show apps", "done \"Açık uygulamaların burada.\""]),
    ("Telefonu yeniden başlat", &["power restart"]),
    ("Telefonu yeniden başlatır mısın", &["power restart"]),
    ("Telefonu tamamen kapat", &["power off"]),
    ("Spotify uygulamasını sil", &["uninstall \"Spotify\""]),
    ("Spotify uygulamasını telefondan kaldır", &["uninstall \"Spotify\""]),
    ("Her şeyi kapat", &["close all"]),
    ("Uygulamaların hepsini kapat", &["close all"]),
    ("Telefonumdaki açık uygulamaları kapat", &["close all"]),
    ("Arka plandaki uygulamaları kapat", &["close all"]),
    ("Kalan uygulamaları kapat", &["close all"]),
    ("Ana ekranımdaki tüm uygulamaları kategorilere göre ayır ve paketle", &["icons"]),
    ("Uygulamalarımı kategorilere ayırır mısın", &["icons"]),
    ("Ana ekranımı eski haline getir", &["icons back"]),
    ("Spotify'ı kapatır mısın", &["close \"Spotify\""]),
    ("Wi-Fi'ı kapat", &["switch \"Wi-Fi\" off"]),
    ("wifi'yi açar mısın", &["switch \"wifi\" on"]),
    ("Bluetooth'u kapat", &["switch \"Bluetooth\" off"]),
    ("bluetooth aç", &["switch \"bluetooth\" on"]),
    ("Bluetoothu kapatır mısın", &["switch \"Bluetooth\" off"]),
    ("Uçak modunu aç", &["switch \"Uçak modu\" on"]),
    ("Telefonu uçak moduna al", &["switch \"uçak modu\" on"]),
    ("Uçak modundan çık", &["switch \"Uçak modu\" off"]),
    ("Mobil veriyi kapat", &["switch \"Mobil veri\" off"]),
    ("Telefonun düşük güç modunu aç", &["switch \"düşük güç modu\" on"]),
    ("Pil tasarrufunu aç", &["switch \"Pil tasarrufu\" on"]),
    ("Pil tasarruf moduna geç", &["switch \"Pil tasarruf modu\" on"]),
    ("Hotspot'u aç", &["switch \"Hotspot\" on"]),
    ("Kişisel erişim noktasını kapat", &["switch \"Kişisel erişim noktası\" off"]),
    ("Konumu kapat", &["switch \"Konum\" off"]),
    ("Telefonu sessize al", &["switch \"Sessiz Mod\" on"]),
    ("Sessiz modu kapat", &["switch \"Sessiz mod\" off"]),
    ("Klavye seslerini kapat", &["switch \"Klavye sesleri\" off"]),
    ("Otomatik parlaklığı kapat", &["switch \"Otomatik parlaklığ\" off"]),
    ("WhatsApp bildirimlerini kapat", &["notifications \"WhatsApp\" off"]),
    ("Spotify'ın bildirimlerini aç", &["notifications \"Spotify\" on"]),
    ("Spotify'dan gelen bildirimleri kapat", &["notifications \"Spotify\" off"]),
    ("Bluetooth ayarlarını aç", &["page \"Bluetooth ayarları\""]),
    ("Kamera ayarlarını açar mısın", &["page \"Kamera ayarları\""]),
    ("Erişilebilirlik ayarlarına git", &["page \"Erişilebilirlik ayarları\""]),
    ("Erişilebilirliği aç", &["page \"Erişilebilirliğ\""]),
    ("Pil sağlığını göster", &["page \"Pil sağlığı\""]),
    ("Pil sağlığımı gösterir misin", &["page \"Pil sağlığım\""]),
    ("Ekran süremi göster", &["page \"Ekran sürem\""]),
    ("Ayarlardan yazılım güncellemeyi aç", &["page \"yazılım güncelleme\""]),
    ("Telefon ayarlarını aç", &["page \"Telefon ayarları\""]),
    ("Bildirim ayarlarını aç", &["page \"Bildirim ayarları\""]),
    ("Yazı boyutu ayarını aç", &["page \"Yazı boyutu ayarı\""]),
    ("Depolamayı göster", &["page \"Depolama\""]),
    ("Duvar kağıdı ayarlarını aç", &["page \"Duvar kağıdı ayarları\""]),
    ("Pil sağlığım kaç", &["page \"Pil Sağlığı\"", "answer value of \"Maksimum Kapasite\""]),
    ("Pilim kaç kere şarj oldu", &["page \"Pil Sağlığı\"", "answer value of \"Devir Sayısı\""]),
    ("Gizlilik ayarlarına gir", &["page \"Gizlilik ayarları\""]),
    ("Ekran görüntülerimi göster", &["page \"Ekran görüntülerim\""]),
    ("Videolarımı aç", &["page \"Videolarım\""]),
    ("Son çektiğim fotoğrafı göster", &["page \"Son Fotoğraf\""]),
    ("Favori fotoğraflarımı göster", &["page \"Favori fotoğraflarım\""]),
    ("Son aramaları göster", &["page \"Son Aramalar\""]),
    ("Cevapsız aramaları göster", &["page \"Cevapsız aramalar\""]),
    ("Arama geçmişini aç", &["page \"Arama geçmişi\""]),
    ("Ön kamerayı aç", &["page \"Ön kamera\""]),
    ("Selfie kamerasını açar mısın", &["page \"Selfie kamerası\""]),
    ("Güncellemeleri göster", &["page \"Güncellemeler\""]),
    ("Aboneliklerimi göster", &["page \"Aboneliklerim\""]),
    ("Adım sayımı göster", &["page \"Adım sayım\""]),
    ("Halkalarımı göster", &["page \"Halkalarım\""]),
    ("Yeni not aç", &["open \"Notlar\"", "tap \"Yeni not\"", "done \"Yeni not açık.\""]),
    ("Rehberi aç", &["page \"Rehber\""]),
    ("Silinen fotoğrafları göster", &["page \"Silinen fotoğraflar\""]),
    ("Feneri aç", &["switch \"Fener\" on"]),
    ("El fenerini açar mısın", &["switch \"El feneri\" on"]),
    ("Feneri yak", &["switch \"El Feneri\" on"]),
    ("Fenerimi kapat", &["switch \"Fenerim\" off"]),
    ("Yön kilidini aç", &["switch \"Yön kilidi\" on"]),
    ("Ekran döndürme kilidini kapat", &["switch \"Ekran döndürme kilidi\" off"]),
    ("Ekran dönmesin", &["switch \"Yönü Kilitle\" on"]),
    ("Ana ekrana dön", &["show home", "done \"Ana ekrandasın.\""]),
    ("Ana ekrana döner misin", &["show home", "done \"Ana ekrandasın.\""]),
    ("Telefonun ana ekranını aç", &["show home", "done \"Ana ekrandasın.\""]),
    ("Yazıları büyüt", &["text bigger"]),
    ("Telefondaki yazıları biraz büyütür müsün", &["text bigger"]),
    ("Yazılar çok küçük", &["text bigger"]),
    ("Yazı boyutunu küçült", &["text smaller"]),
    ("Yazı boyutunu normale döndür", &["text usual"]),
    ("Ekranı siyah beyaz yap", &["display gray on"]),
    ("Telefonu siyah beyaz moda geçir", &["display gray on"]),
    ("Ekranı tekrar renkli yap", &["display gray off"]),
    ("Animasyonları kapat", &["display calm on"]),
    ("Saydamlığı azalt", &["display solid on"]),
    ("Kontrastı artır", &["display contrast on"]),
    ("Siyah beyaz moddan çık", &["display gray off"]),
    ("Geri dön", &["back", "done \"\""]),
    ("bir geri gider misin", &["back", "done \"\""]),
    ("Aşağı kaydır", &["scroll down", "done \"\""]),
    ("Biraz daha aşağı in", &["scroll down", "done \"\""]),
    ("Sayfayı kaydırır mısın", &["scroll down", "done \"\""]),
    ("yukarı çık", &["scroll up", "done \"\""]),
    ("En başa dön", &["scroll top", "done \"\""]),
    ("Sayfanın başına git", &["scroll top", "done \"\""]),
];

/// Somebody has to think about these.
const OTHERS: [&str; 83] = [
    "Uygulamaları kapatma", "Uygulamaları kapattın mı", "Uygulamaları kapatmadan önce sor", "Uygulamaları kapat ve telefonu kilitle", "Uygulamaları sil", "Uygulamaları güncelle",
    "WhatsApp'ı kapatma", "WhatsApp'ı kapat ve Spotify'ı aç", "WhatsApp'ı ve Spotify'ı kapat", "WhatsApp'ı sil", "Saati kapat", "Telefonu kapat", "Kapıyı kapat", "Işıkları kapat", "Alarmı kapat",
    "Ali'yi kapat", "Sesi açma", "Sesi aç mı", "Sesi kısık mı", "Alarmın sesini kıs", "Sesi yüzde kaç", "Sesi yüzde yüz elli yap", "Sesli mesaj aç", "Sesi aç ve müziği durdur",
    "Parlaklık kaç", "Parlaklığı kim artırdı", "Müziği durdurma", "Müzik aç", "Müziği ne zaman durdurdun", "Karanlık mod açık mı", "Karanlık modu akşam 8'de aç", "Ekran görüntüsünü sil", "Ekran görüntüsünü Ali'ye gönder", "Ekran kaydı al",
    "Bildirimleri kapat", "Haritayı kapat", "Telefonu ne zaman yeniden başlattım", "Telefonu kilitleme", "Uygulamasını kapat",
    "Kamerayı aç", "Safari'yi aç", "WhatsApp ayarlarını aç", "Wi-Fi açık mı", "Wi-Fi şifresini göster", "Bluetooth'u kapatma", "Bluetooth'u kapat ve müziği durdur", "Bluetooth kulaklığa bağlan", "Rahatsız etme modunu aç", "Odak modunu aç",
    "Ali'nin bildirimlerini kapat", "Siri'yi aç", "VPN'i kapat", "Pil yüzde kaç", "Pili değiştir", "Ayarları kapat", "Konumu Ali'ye gönder", "Akşam 11'de uçak modunu aç", "Evden çıkınca Wi-Fi'ı kapat", "Uçak modu ne işe yarar", "Ses kaydını aç",
    "Telefonun ayarlarını sıfırla", "Fotoğrafı siyah beyaz yap", "Bu yazıyı büyüterek oku", "Yazıları kopyala", "Ekranı büyüt", "Notun yazısını küçült",
    "Fotoğrafları aç", "Ali'nin fotoğraflarını göster", "Son mesajı göster", "Son fotoğrafı sil", "Dünkü fotoğrafları göster", "Aboneliğimi iptal et", "Ekran görüntüsünü göster", "Cihazlarımı göster", "Adım sayımı artır", "Yeni notu Ali'ye gönder",
    // what stands on the page decides about these
    "Devam'a bas", "Sepetim'i aç", "Beğen", "Geri al", "Aşağıdaki linki aç", "Yukarıdaki numarayı ara", "Eve geri dönüş yolunu göster",
];

/// The same on an English phone. It knows these, and nothing of the Turkish ones.
const ASKED_IN_ENGLISH: [(&str, &[&str]); 115] = [
    ("close all apps", &["close all"]),
    ("Close all the apps.", &["close all"]),
    ("can you close all apps please", &["close all"]),
    ("close my open apps", &["close all"]),
    ("close everything", &["close all"]),
    ("quit all apps", &["close all"]),
    ("close all background apps", &["close all"]),
    ("close everything except Spotify", &["close all but \"Spotify\""]),
    ("close all apps but WhatsApp", &["close all but \"WhatsApp\""]),
    ("close everything other than Spotify", &["close all but \"Spotify\""]),
    ("close WhatsApp", &["close \"WhatsApp\""]),
    ("close the Spotify app", &["close \"Spotify\""]),
    ("quit Spotify", &["close \"Spotify\""]),
    ("lock the phone", &["lock"]),
    ("lock my iPhone", &["lock"]),
    ("turn off the screen", &["lock"]),
    ("take a screenshot", &["screenshot"]),
    ("screenshot this", &["screenshot"]),
    ("turn up the volume", &["sound up"]),
    ("turn the volume down a bit", &["sound down"]),
    ("mute the phone", &["sound 0"]),
    ("set the volume to 40 percent", &["sound 40"]),
    ("set volume to 70", &["sound 70"]),
    ("set the volume to half", &["sound 50"]),
    ("increase the brightness", &["light up"]),
    ("make the screen a little brighter", &["light up"]),
    ("dim the screen", &["light down"]),
    ("set brightness to 20 percent", &["light 20"]),
    ("pause the music", &["media pause"]),
    ("stop the video", &["media pause"]),
    ("resume the music", &["media play"]),
    ("next song", &["media next"]),
    ("skip this song", &["media next"]),
    ("previous song", &["media previous"]),
    ("dark mode on", &["dark on"]),
    ("turn on dark mode", &["dark on"]),
    ("switch to dark mode", &["dark on"]),
    ("turn off dark mode", &["dark off"]),
    ("switch to light mode", &["dark off"]),
    ("make the text bigger", &["text bigger"]),
    ("increase the font size", &["text bigger"]),
    ("make the text smaller", &["text smaller"]),
    ("reset the text size", &["text usual"]),
    ("make the screen black and white", &["display gray on"]),
    ("turn off grayscale", &["display gray off"]),
    ("reduce motion", &["display calm on"]),
    ("reduce transparency", &["display solid on"]),
    ("increase contrast", &["display contrast on"]),
    ("go home", &["show home", "done \"You are on your Home Screen.\""]),
    ("open Control Center", &["show controls", "done \"Control Center is open.\""]),
    ("show my notifications", &["show notifications", "done \"Your notifications are open.\""]),
    ("show open apps", &["show apps", "done \"Here are your open apps.\""]),
    ("restart my phone", &["power restart"]),
    ("shut down the phone", &["power off"]),
    ("delete the Spotify app", &["uninstall \"Spotify\""]),
    ("uninstall Spotify", &["uninstall \"Spotify\""]),
    ("organize my home screen", &["icons"]),
    ("sort my apps into folders", &["icons"]),
    ("put my home screen back", &["icons back"]),
    ("turn on airplane mode", &["switch \"airplane mode\" on"]),
    ("turn airplane mode off", &["switch \"airplane mode\" off"]),
    ("turn on the flashlight", &["switch \"flashlight\" on"]),
    ("turn the flashlight off", &["switch \"flashlight\" off"]),
    ("turn wifi off", &["switch \"wifi\" off"]),
    ("turn off Wi-Fi", &["switch \"Wi-Fi\" off"]),
    ("Bluetooth on", &["switch \"Bluetooth\" on"]),
    ("enable low power mode", &["switch \"low power mode\" on"]),
    ("turn on Always On Display", &["switch \"Always On Display\" on"]),
    ("put my phone on silent", &["switch \"Silent Mode\" on"]),
    ("lock screen rotation", &["switch \"Lock Rotation\" on"]),
    ("stop notifications from Instagram", &["notifications \"Instagram\" off"]),
    ("turn off WhatsApp notifications", &["notifications \"WhatsApp\" off"]),
    ("turn on notifications for Spotify", &["notifications \"Spotify\" on"]),
    ("mute Instagram notifications", &["notifications \"Instagram\" off"]),
    ("open battery settings", &["page \"battery settings\""]),
    ("open Bluetooth settings", &["page \"Bluetooth settings\""]),
    ("open camera settings", &["page \"camera settings\""]),
    ("show battery health", &["page \"battery health\""]),
    ("go to accessibility", &["page \"accessibility\""]),
    ("open software update", &["page \"software update\""]),
    ("show storage", &["page \"storage\""]),
    ("open the front camera", &["page \"front camera\""]),
    ("open the latest photo", &["page \"Last Photo\""]),
    ("show my recent calls", &["page \"Recent Calls\""]),
    ("show my steps", &["page \"My Steps\""]),
    ("show my screenshots", &["page \"My Screenshots\""]),
    ("who called me", &["page \"Recent Calls\"", "look"]),
    ("how many steps have I taken today", &["page \"Step Count\"", "look"]),
    ("what's my battery health", &["page \"Battery Health\"", "answer value of \"Maximum Capacity\""]),
    ("create a new note", &["open \"Notes\"", "tap \"New Note\"", "done \"A new note is open.\""]),
    ("go back", &["back", "done \"\""]),
    ("scroll down", &["scroll down", "done \"\""]),
    ("scroll to the top", &["scroll top", "done \"\""]),
    ("close all apps for me", &["close all"]),
    ("take a screenshot now", &["screenshot"]),
    ("turn off Wi-Fi for me please", &["switch \"Wi-Fi\" off"]),
    ("scroll down now please", &["scroll down", "done \"\""]),
    ("kill all apps", &["close all"]),
    ("shut everything", &["close all"]),
    ("kill Spotify", &["close \"Spotify\""]),
    ("shut the Spotify app", &["close \"Spotify\""]),
    ("kill everything except WhatsApp", &["close all but \"WhatsApp\""]),
    ("close everything that's open", &["close all"]),
    ("close all the apps I have open", &["close all"]),
    ("quit everything that I have open", &["close all"]),
    ("turn on flight mode", &["switch \"flight mode\" on"]),
    ("flight mode off", &["switch \"flight mode\" off"]),
    ("turn my flashlight on", &["switch \"flashlight\" on"]),
    ("switch off my Bluetooth", &["switch \"Bluetooth\" off"]),
    ("enable my hotspot", &["switch \"hotspot\" on"]),
    ("start a new note", &["open \"Notes\"", "tap \"New Note\"", "done \"A new note is open.\""]),
    ("write a new note", &["open \"Notes\"", "tap \"New Note\"", "done \"A new note is open.\""]),
    ("show me the battery page in settings", &["page \"battery page\""]),
    ("take me to the battery page in settings", &["page \"battery page\""]),
    ("take me to accessibility", &["page \"accessibility\""]),
];

/// Somebody has to think about these.
const OTHERS_IN_ENGLISH: [&str; 97] = ["open the door", "how do I close all apps", "did you close all apps", "don't close all apps", "don't turn on airplane mode", "do not turn off Wi-Fi", "remind me to turn off the light", "turn off the light", "turn off the lights in the kitchen", "open the second one", "close it", "open it", "turn it on", "open that", "close the other one", "close all apps and lock the phone", "turn on airplane mode and close Spotify", "turn on airplane mode at 8", "turn off Wi-Fi when I leave home", "turn off bluetooth tomorrow", "close WhatsApp and Spotify", "close all apps except the one I'm using", "close the door", "close this tab", "close the window", "delete Spotify from my list", "delete all my photos", "delete the note", "uninstall it", "mute Anna", "mute this chat", "turn off notifications", "turn off all notifications", "stop notifications from my mom", "turn off notifications from Anna", "is airplane mode on", "is the Wi-Fi on", "what is the Wi-Fi password", "why is Bluetooth off", "connect to the Bluetooth headphones", "turn on Do Not Disturb", "turn off the VPN", "turn off the phone", "turn the volume up and pause the music", "is the volume up", "set the volume to a hundred and fifty", "lower the alarm volume", "pause the download", "play music", "play the next episode", "skip the ad", "take a screenshot and send it to Tom", "delete the screenshot", "record the screen", "make the photo black and white", "make the text bigger in this note", "increase my steps", "open my bank", "open a tab", "open the second tab", "open the page I saw yesterday", "show me the last message", "show Anna's photos", "show the photos from Friday", "delete the last photo", "cancel my subscription", "restart the video", "reset my phone settings", "go to the next page", "tap Continue", "like it", "undo that", "open the link below", "call the number above", "open a restaurant near me", "order a pizza", "text Tom I'm late", "not now", "close all apps for now", "turn off Wi-Fi in an hour", "kill time", "kill the lights", "shut the door", "shut the window now", "kill the music", "close everything that's wrong", "delete everything I have", "start a new chat", "write a note to Anna", "write a new message", "turn on my TV", "turn on do not disturb", "turn off flight mode when we land", "take me to the airport", "show me the battery page in Spotify", "start the car", "open the flight app store"];

#[test]
fn plain_english_requests_need_no_thought() {
    Language::English.within(|| {
        let catalog = installed();
        let wrong: Vec<_> = ASKED_IN_ENGLISH.iter().map(|(said, lines)| (said, abilities::known(said, &[], &catalog), lines)).filter(|(_, known, lines)| known.as_ref().is_none_or(|known| known != *lines)).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    });
}

#[test]
fn what_only_sounds_like_it_in_english_is_thought_about() {
    Language::English.within(|| {
        let catalog = installed();
        let wrong: Vec<_> = OTHERS_IN_ENGLISH.iter().filter_map(|said| abilities::known(said, &[], &catalog).or_else(|| abilities::opening(said, &[], &catalog)).map(|lines| (said, lines))).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    });
}

#[test]
fn a_phone_knows_the_sentences_of_its_own_language_only() {
    let catalog = installed();
    for (said, _) in ASKED_IN_ENGLISH {
        assert_eq!(abilities::known(said, &[], &catalog), None, "{said}");
    }
    Language::English.within(|| {
        for (said, _) in ASKED {
            assert_eq!(abilities::known(said, &[], &installed()), None, "{said}");
        }
    });
}

#[test]
fn an_app_is_opened_in_english() {
    Language::English.within(|| {
        let opened = |said: &str| abilities::opening(said, &[], &installed()).map(|lines| lines.join(" | "));
        for (said, app, name) in [("open Spotify", "Spotify", "Spotify"), ("Open the camera.", "Camera", "camera"), ("can you open the WhatsApp app", "WhatsApp", "WhatsApp"), ("launch App Store", "App Store", "App Store")] {
            assert_eq!(opened(said), Some(format!("open \"{app}\" | done \"{name} is open.\"")), "{said}");
        }
        for said in ["open the door", "open Spotify and play", "open Spotify on my laptop", "how do I open Spotify", "don't open Spotify", "open it"] {
            assert_eq!(opened(said), None, "{said}");
        }
    });
}

/// Half of them by somebody who had not seen the code. What only sounds like one of these is left to whoever thinks, and at least so many need nobody.
#[test]
fn english_sentences_of_others_are_taken_for_nothing_else() {
    #[derive(serde::Deserialize)]
    struct Sentence {
        said: String,
    }
    #[derive(serde::Deserialize)]
    struct Exam {
        at_once: Vec<Sentence>,
        only_sounds_like_it: Vec<Sentence>,
    }
    let exam: Exam = serde_json::from_str(include_str!("planner/english-habits.json")).expect("the sentences can be read");
    let app = |(bundle_id, name): (&str, &str)| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    let phone = Catalog::new([
        (CHATS, "WhatsApp"), ("com.spotify.client", "Spotify"), (NOTES, "Notes"), ("com.apple.mobiletimer", "Clock"), ("com.apple.mobilephone", "Phone"), ("com.apple.Music", "Music"), ("com.apple.Maps", "Maps"),
        ("com.apple.mobileslideshow", "Photos"), ("com.apple.camera", "Camera"), ("com.apple.AppStore", "App Store"), ("com.apple.Health", "Health"), ("com.apple.Fitness", "Fitness"), ("com.burbn.instagram", "Instagram"),
        ("com.apple.mobilesafari", "Safari"), ("com.apple.Preferences", "Settings"), ("com.apple.mobilemail", "Mail"), ("com.apple.MobileSMS", "Messages"), ("com.apple.mobilecal", "Calendar"), ("com.apple.reminders", "Reminders"),
        ("com.google.ios.youtube", "YouTube"), ("com.netflix.Netflix", "Netflix"), ("com.zhiliaoapp.musically", "TikTok"), ("com.apple.calculator", "Calculator"), ("com.apple.weather", "Weather"),
    ].map(app).to_vec());
    Language::English.within(|| {
        let is_known = |one: &&Sentence| abilities::known(&one.said, &[], &phone).or_else(|| abilities::opening(&one.said, &[], &phone)).is_some();
        let taken: Vec<&str> = exam.only_sounds_like_it.iter().filter(is_known).map(|one| one.said.as_str()).collect();
        assert!(taken.is_empty(), "{taken:?}");
        let known = exam.at_once.iter().filter(is_known).count();
        assert!(known >= 73, "{known} of {}", exam.at_once.len());
    });
}

#[test]
fn an_app_is_opened_by_its_name_or_as_an_app() {
    Language::English.within(|| {
        let opened = |said: &str| abilities::opening(said, &[], &installed()).map(|lines| lines[0].clone());
        for (said, app) in [
            ("Spotify", "Spotify"), ("Spotify please", "Spotify"), ("App Store now", "App Store"), ("get Spotify open", "Spotify"), ("get the Spotify app open for me", "Spotify"), ("open my Photos", "Photos"),
            ("open up Spotify", "Spotify"), ("open the Clock app", "Clock"), ("open the Notes app", "Notes"), ("launch my Music app now", "Music"), ("open the Phone app", "Phone"),
        ] {
            assert_eq!(opened(said), Some(format!("open \"{app}\"")), "{said}");
        }
        for said in ["Clock", "Notes", "music", "mail", "my bank", "the app", "open the app", "Spotify and Maps", "not Spotify", "get the door open", "get Spotify", "open my bank app", "open the Clock app and set an alarm", "don't open the Notes app", "Spotify tomorrow"] {
            assert_eq!(opened(said), None, "{said}");
        }
        let asked = Some(("play something", "Where should I play it?"));
        assert!(abilities::may_be_an_answer("Spotify", asked) && !abilities::may_be_an_answer("open Spotify", asked));
        assert!(!abilities::may_be_an_answer("Spotify", Some(("what time is it", "It is noon."))) && !abilities::may_be_an_answer("Spotify", None));
    });
}

#[tokio::test(start_paused = true)]
async fn an_english_request_is_done_on_the_phone_without_a_thought() {
    Language::English
        .during(async {
            let world = World::new();
            world.open(&[NOTES, MAPS]);
            assert_eq!(done(&world, "close all apps").await, (told("I closed 2 apps."), 0));
            assert_eq!(done(&world, "take a screenshot").await, (told("I took a screenshot."), 0));
        })
        .await;
}

#[test]
fn plain_requests_need_no_thought() {
    let catalog = installed();
    for (said, lines) in ASKED {
        let expected: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
        assert_eq!(abilities::known(said, &[], &catalog), Some(expected), "{said}");
    }
}

#[test]
fn what_only_sounds_like_it_is_thought_about() {
    for said in OTHERS {
        assert_eq!(abilities::known(said, &[], &installed()), None, "{said}");
    }
}

/// The same request with what everyday speech hangs on its order: "kapatsana", "kapatıver". `None` where it does not end in an order.
fn casually(said: &str) -> Option<[String; 2]> {
    let (start, order) = said.rsplit_once(' ')?;
    let is_order = ["aç", "kapat", "al", "yap", "göster", "git", "dön", "kilitle", "başlat", "kıs", "getir", "indir", "artır", "azalt", "düşür", "durdur", "geç", "geçir", "büyüt", "küçült", "çık", "in", "kaydır", "sil", "oku", "gir", "yak"].contains(&order);
    let vowel = order.chars().rev().find(|letter| "aeıioöuü".contains(*letter))?;
    let (coaxing, helping) = (if "aıou".contains(vowel) { "sana" } else { "sene" }, if order.ends_with(vowel) { "y" } else { "" });
    let quick = match vowel { 'a' | 'ı' => "ıver", 'e' | 'i' => "iver", 'o' | 'u' => "uver", _ => "üver" };
    let stem = if order == "git" { "gid" } else { order };
    is_order.then(|| [format!("{start} {order}{coaxing}"), format!("{start} {stem}{helping}{quick}")])
}

#[test]
fn a_casual_order_leads_to_the_same_as_the_plain_one() {
    let catalog = installed();
    let pairs: Vec<(&str, String)> = ASKED.iter().map(|(said, _)| *said).chain(OTHERS).filter_map(|said| casually(said).map(|casual| (said, casual))).flat_map(|(said, casual)| casual.map(|casual| (said, casual))).collect();
    assert!(pairs.len() > 200, "{}", pairs.len());
    for (plain, casual) in pairs {
        assert_eq!(abilities::known(&casual, &[], &catalog), abilities::known(plain, &[], &catalog), "{casual}");
    }
    for said in ["Uygulamaları kapatmasana", "Telefonu yeniden başlatmasana", "Telefonu yeniden başlatsan", "Sesi açmayıver", "Ekranı bu sene"] {
        assert_eq!(abilities::known(said, &[], &catalog), None, "{said}");
    }
}

fn lines(said: &str) -> Vec<String> {
    abilities::known(said, &[], &phone::catalog()).unwrap_or_else(|| panic!("nobody has to think about {said}"))
}

/// Does it without a thought, and tells what the owner hears and how often somebody was asked whether he wants it.
async fn done(world: &World, said: &str) -> (Outcome, usize) {
    let mut team = Team::new(&["fail \"nobody asked\""], &["asked"]);
    let report = carry_out(world, said, lines(said), &mut team).await;
    assert_eq!(report.thoughts, 0, "{said}: {report:?}");
    (report.outcome, team.judge.mind.asked.len())
}

fn told(text: &str) -> Outcome {
    Outcome::Done(text.to_owned())
}

#[tokio::test(start_paused = true)]
async fn all_apps_are_closed_but_our_own() {
    let world = World::new();
    world.open(&[NOTES, MAPS, CHATS, "com.apple.weather", "com.apple.mobilecal", "com.apple.reminders", "com.apple.AppStore", OWN]);
    assert_eq!(done(&world, "Telefondaki uygulamaları kapat").await, (told("7 uygulamayı kapattım."), 0));
    assert_eq!(world.apps(), (HOME.to_owned(), vec![OWN.to_owned()]));
    assert_eq!(done(&world, "Tüm uygulamaları kapat").await.0, told("Açık uygulama yoktu."));
}

#[tokio::test(start_paused = true)]
async fn one_app_is_closed_wherever_it_lies() {
    let world = World::new();
    world.open(&[NOTES, MAPS, "com.apple.weather", "com.apple.mobilecal", "com.apple.reminders", CHATS]);
    // the notes are the last of six cards, and he was in another app
    assert_eq!(done(&world, "mobilenotes uygulamasını kapat").await.0, told("mobilenotes kapandı."));
    assert_eq!((world.apps().0.as_str(), world.apps().1.contains(&NOTES.to_owned())), (CHATS, false));
    // the one he was in leaves him on the home screen
    assert_eq!(done(&world, "WhatsApp'ı kapat").await.0, told("WhatsApp kapandı."));
    assert_eq!(world.apps().0, HOME);
}

/// Opening it once more would take iOS up to 0.6 s. Only if something lies over it and no card is to be seen, that has to be.
#[tokio::test(start_paused = true)]
async fn the_app_he_looks_at_is_not_opened_to_be_closed() {
    let deeds = async |panel: Option<Place>| {
        let world = World::new();
        world.open(&[NOTES, CHATS]);
        if let Some(panel) = panel {
            world.phone(&Fate::new(&[])).perform(&Command::Show(panel)).await.expect("the phone is there");
        }
        let (fate, start) = (Fate::new(&[]), Instant::now());
        let report = carry_out_on(&mut world.phone(&fate), "WhatsApp'ı kapat", lines("WhatsApp'ı kapat"), None, &mut Team::new(&["fail \"nobody asked\""], &["asked"])).await;
        assert_eq!((report.outcome, world.apps()), (told("WhatsApp kapandı."), (HOME.to_owned(), vec![NOTES.to_owned()])), "{panel:?}");
        // nobody waits in vain for as long as a slow phone may take
        assert!(start.elapsed() < Duration::from_millis(2500), "{panel:?}: {:?}", start.elapsed());
        fate.moments().iter().filter(|moment| **moment == Moment::Before).count()
    };
    // the app switcher and the way home
    assert_eq!(deeds(None).await, 2);
    // the app switcher in vain, the app, the app switcher and the way home
    for panel in [Place::Controls, Place::Notifications] {
        assert_eq!(deeds(Some(panel)).await, 4, "{panel:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn some_stay_open_if_he_says_so() {
    let world = World::new();
    world.open(&[NOTES, MAPS, CHATS]);
    assert_eq!(done(&world, "WhatsApp dışındaki tüm uygulamaları kapat").await.0, told("2 uygulamayı kapattım."));
    assert_eq!(world.apps().1, [CHATS]);
}

#[tokio::test(start_paused = true)]
async fn the_phone_is_only_told_and_not_looked_at() {
    let world = World::new();
    for (said, text, fact) in [
        ("Sesi yüzde 50 yap", "Ses yüzde 50.", "komut: Press([(VolumeDown, 16), (VolumeUp, 8)])"),
        ("Telefonu kilitle", "Kilitledim.", "komut: Lock"),
        ("Ekran görüntüsü al", "Ekran görüntüsünü aldım.", "komut: Screenshot"),
        ("Karanlık modu aç", "Karanlık görünüm açık.", "komut: Look(Dark, true)"),
        ("Müziği durdur", "Durdurdum.", "komut: Press([(Pause, 1)])"),
        ("Ekranı siyah beyaz yap", "Ekran siyah beyaz.", "komut: Look(Gray, true)"),
        ("Yazıları küçült", "Yazılar küçüldü.", "komut: Text(Smaller)"),
        ("Yazıları biraz daha büyüt", "Zaten öyle, daha fazlası yok.", "komut: Text(Bigger)"),
    ] {
        assert_eq!(done(&world, said).await, (told(text), 0), "{said}");
        assert_eq!(world.facts().last().map(String::as_str), Some(fact), "{said}");
    }
}

/// The Mac loses the phone, so he is asked whatever the judge thinks, and nothing happens without his yes.
#[tokio::test(start_paused = true)]
async fn the_phone_starts_anew_only_if_the_owner_agrees() {
    for (said, is_given, expected) in ["Telefonu yeniden başlat", "Telefonu yeniden başlatsana", "Telefonu yeniden başlatıver"].iter().flat_map(|said| [(*said, true, vec!["komut: Restart".to_owned()]), (*said, false, Vec::new())]) {
        let world = World::new();
        let mut team = Team::new(&["fail \"olmadı\""], &["asked"]);
        let (ask, mut questions) = mpsc::unbounded_channel();
        let answering = tokio::spawn(async move {
            let (card, reply): (freefall::consent::Inquiry, tokio::sync::oneshot::Sender<bool>) = questions.recv().await.expect("a question");
            reply.send(is_given).expect("somebody waits");
            card.content
        });
        team.owner = Some(ask);
        carry_out(&world, said, lines(said), &mut team).await;
        assert_eq!((answering.await.expect("no panic").as_str(), world.facts()), ("Telefonu yeniden başlat", expected));
    }
}

/// Nothing asks "really?" after an app was removed, so each of them needs a word of its own, and the one that goes is the one in the question.
#[tokio::test(start_paused = true)]
async fn every_app_that_goes_was_asked_about_by_its_name() {
    let gone = |lines: &'static [&'static str]| async move {
        let (world, mut team) = (World::new(), Team::new(lines, &["asked"]));
        carry_out(&world, "Bunları sil", Vec::new(), &mut team).await;
        (world.facts().len(), team.judge.mind.asked.len())
    };
    assert_eq!(gone(&["uninstall \"Maps\"", "done \"Sildim.\""]).await, (1, 1));
    assert_eq!(gone(&["uninstall \"Maps\"", "uninstall \"WhatsApp\"", "done \"Sildim.\""]).await, (2, 2));
    assert_eq!(gone(&["uninstall \"whatsapp\"", "done \"Sildim.\""]).await, (1, 1));
    // only WhatsApp is there, and nobody is asked about something else
    assert_eq!(gone(&["uninstall \"WhatsApp Business\"", "fail \"Yok.\""]).await, (0, 0));
}

/// A line of the model is as good as a sentence of the owner's.
#[tokio::test(start_paused = true)]
async fn the_model_has_the_same_done() {
    let world = World::new();
    world.open(&[NOTES, MAPS]);
    let report = carry_out(&world, "Haritayı kapat, sesi de kıs", Vec::new(), &mut Team::new(&["close \"Maps\"", "sound down"], &["asked"])).await;
    assert_eq!((report.outcome, report.thoughts), (told("Maps kapandı. Sesi kıstım."), 1));
    assert_eq!(world.apps().1, [NOTES]);
}

/// Sonnet wrote its thinking down once, with the step at the end of it and done right after. The step is taken (`action::unglued`).
#[tokio::test(start_paused = true)]
async fn a_step_at_the_end_of_a_thought_is_taken() {
    let world = World::new();
    world.open(&[NOTES, MAPS]);
    let mut team = Team::new(&["The map is open. Close it.close \"Maps\"", "done \"Harita kapandı.\""], &["asked"]);
    let report = carry_out(&world, "Haritayı kapat", Vec::new(), &mut team).await;
    assert_eq!((report.outcome, report.thoughts), (told("Harita kapandı."), 1));
    assert_eq!(world.apps().1, [NOTES]);
}

/// Who only speaks of a step and is done has done nothing.
#[tokio::test(start_paused = true)]
async fn nothing_is_done_as_long_as_no_step_was_read() {
    let world = World::new();
    world.open(&[NOTES, MAPS]);
    let mut team = Team::new(&["The map is open. I close it now.", "done \"Harita kapandı.\""], &["asked"]);
    team.claude.then(&["close \"Maps\""]);
    let report = carry_out(&world, "Haritayı kapat", Vec::new(), &mut team).await;
    assert_eq!((report.outcome, report.thoughts), (told("Maps kapandı."), 2));
    assert_eq!(world.apps().1, [NOTES]);
    // it may have been said after other steps, and those must not be taken again
    assert!(team.claude.asked[1].contains("must not be repeated"), "{}", team.claude.asked[1]);
}

#[tokio::test(start_paused = true)]
async fn a_switch_is_turned_and_he_is_back_where_he_was() {
    let world = World::paced(Pace { answer: Duration::from_millis(12), blank: Duration::from_millis(700) });
    world.open(&[MAPS]);
    assert_eq!(done(&world, "Düşük güç modunu aç").await, (told("Düşük Güç Modu açık."), 0));
    assert_eq!((world.is_on("Düşük Güç Modu"), world.is_on("Uyarlanabilir Güç"), world.apps().0.as_str()), (true, false, MAPS));
    // it is on already, and stays so
    assert_eq!(done(&world, "Pil tasarrufunu aç").await.0, told("Düşük Güç Modu açık."));
    assert!(world.is_on("Düşük Güç Modu"));
    world.switch_on(&["Bildirimlere İzin Ver"]);
    assert_eq!(done(&world, "WhatsApp bildirimlerini kapat").await, (told("WhatsApp bildirimleri kapalı."), 0));
    assert_eq!((world.is_on("Bildirimlere İzin Ver"), world.apps().0.as_str()), (false, MAPS));
}

/// Without the Wi-Fi this Mac may lose the phone, so he is asked, whatever the mode is.
#[tokio::test(start_paused = true)]
async fn the_wifi_goes_off_only_if_the_owner_agrees() {
    for is_given in [true, false] {
        let world = World::new();
        world.switch_on(&["Wi-Fi"]);
        let mut team = Team::new(&["fail \"olmadı\""], &["asked"]);
        let (ask, mut questions) = mpsc::unbounded_channel();
        let answering = tokio::spawn(async move {
            let (card, reply): (freefall::consent::Inquiry, tokio::sync::oneshot::Sender<bool>) = questions.recv().await.expect("a question");
            reply.send(is_given).expect("somebody waits");
            card.content
        });
        team.owner = Some(ask);
        carry_out(&world, "Wi-Fi'ı kapat", lines("Wi-Fi'ı kapat"), &mut team).await;
        assert_eq!((answering.await.expect("no panic").as_str(), world.is_on("Wi-Fi")), ("Wi-Fi: kapat", !is_given));
    }
}

/// What lies over an app is told by nobody but who asks what is at a place.
#[tokio::test(start_paused = true)]
async fn control_center_is_used_over_the_app_he_is_in() {
    let world = World::new();
    world.open(&[MAPS]);
    assert_eq!(done(&world, "Feneri aç").await, (told("El Feneri açık."), 0));
    assert_eq!((world.is_on("El Feneri"), world.apps().0.as_str()), (true, MAPS));
    assert_eq!(done(&world, "Feneri kapatır mısın").await.0, told("El Feneri kapalı."));
    assert!(!world.is_on("El Feneri"));
    // the model sees the panel and not the app below it, and is back there afterwards
    let mut team = Team::new(&["show notifications", "look"], &["asked"]);
    team.claude.then(&["answer \"Ali yemeğin hazır olduğunu yazmış.\""]);
    let report = carry_out(&world, "Bildirimlerimi oku", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("app \"Bildirimler\"") && team.claude.asked[1].contains("Ali, Yemek hazır") && !team.claude.asked[1].contains("yer:"), "{}", team.claude.asked[1]);
    assert_eq!(report.outcome, Outcome::Answer("Ali yemeğin hazır olduğunu yazmış.".into()));
    let mut team = Team::new(&["show controls", "back", "done \"Kapattım.\""], &["asked"]);
    assert_eq!((carry_out(&world, "Bakıp kapat", Vec::new(), &mut team).await.outcome, world.apps().0.as_str()), (told("Kapattım."), MAPS));
}

/// A switch in Control Center that cannot be turned closes the panel and tells him to look there.
#[tokio::test(start_paused = true)]
async fn control_center_is_closed_when_a_switch_cannot_be_turned() {
    for (how, expected) in [("missing", "shows no such switch"), ("blank", "does not say whether it is on"), ("stuck", "still shows what it did before")] {
        let world = World::new();
        world.open(&[MAPS]);
        match how {
            "missing" => world.hide_control("flashlight"),
            "blank" => world.blank_control("flashlight"),
            _ => world.stick_control("flashlight"),
        }
        let mut team = Team::new(&["fail \"Olmadı.\""], &["asked"]);
        carry_out(&world, "Feneri aç", lines("Feneri aç"), &mut team).await;
        assert!(team.claude.asked[0].contains(expected) && team.claude.asked[0].contains("write show controls to look there"), "{how}: {}", team.claude.asked[0]);
        assert!(!world.panel_open() && world.apps().0 == MAPS, "{how}: the panel is closed and the app is back");
    }
}

/// Where a switch does not turn by itself, whoever thinks sees the page as it is then.
#[tokio::test(start_paused = true)]
async fn what_ios_asks_about_is_left_to_whoever_thinks() {
    let world = World::new();
    world.switch_on(&["Konum Servisleri"]);
    let mut team = Team::new(&["tap \"Kapat\"", "expect \"Konum Servisleri\"", "done \"Konum kapalı.\""], &["asked"]);
    let report = carry_out(&world, "Konumu kapat", lines("Konumu kapat"), &mut team).await;
    assert!(team.claude.asked[0].contains("Konum Servisleri kapatılsın mı?") && team.claude.asked[0].contains("still shows what it did before"), "{}", team.claude.asked[0]);
    assert_eq!((report.outcome, world.is_on("Konum Servisleri")), (told("Konum kapalı."), false));
    // and where there is none
    let mut team = Team::new(&["fail \"Bulamadım.\""], &["asked"]);
    let report = carry_out(&world, "Bluetooth'u aç", lines("Bluetooth'u aç"), &mut team).await;
    assert!(team.claude.asked[0].contains("shows no switch called Bluetooth"), "{}", team.claude.asked[0]);
    assert_eq!(report.outcome, Outcome::Failed("Bulamadım.".into()));
}

#[tokio::test(start_paused = true)]
async fn a_page_of_the_settings_opens_by_its_name() {
    let world = World::new();
    world.open(&[MAPS]);
    assert_eq!(done(&world, "Pil sağlığını göster").await, (told("Pil Sağlığı açık."), 0));
    assert_eq!(world.apps().0, "com.apple.Preferences");
    // what stands on it can be asked for in one breath, also by the model
    let mut team = Team::new(&["page \"Hakkında\"", "answer value of \"iOS Sürümü\""], &["asked"]);
    assert_eq!(carry_out(&world, "Hangi sürüm var", Vec::new(), &mut team).await.outcome, Outcome::Answer("27.2".into()));
}

/// What he sees and calls by its name is pressed, and nobody is asked where it is.
#[tokio::test(start_paused = true)]
async fn what_stands_on_the_page_is_pressed_by_its_name() {
    let world = World::new();
    let mut team = Team::new(&["open \"mobilesafari\" at \"https://ornek.fi\"", "done \"Açık.\""], &["asked"]);
    carry_out(&world, "Örnek sayfasını aç", Vec::new(), &mut team).await;
    let mut nobody = Team::new(&["fail \"asked\""], &["asked"]);
    for (said, page) in [("İletişim formuna bas", "form"), ("Geri", "ornek.fi"), ("sepetim", "sepet"), ("Geri dön", "ornek.fi"), ("İletişim formunu açar mısın", "form")] {
        let known = abilities::known(said, &[], &phone::catalog()).unwrap_or_default();
        let report = carry_out(&world, said, known, &mut nobody).await;
        assert_eq!((report.outcome, report.thoughts, world.page().as_str()), (told(""), 0, page), "{said}");
    }
    // what is not there is looked for by somebody who thinks, and sees the page
    let mut team = Team::new(&["fail \"Yok.\""], &["asked"]);
    let report = carry_out(&world, "Depolama'ya bas", Vec::new(), &mut team).await;
    assert_eq!((report.outcome, report.thoughts), (Outcome::Failed("Yok.".into()), 1));
    assert!(team.claude.asked[0].contains("title \"İletişim\""), "{}", team.claude.asked[0]);
}

/// A switch that no ability knows turns by its name, and the page itself shows that it did.
#[tokio::test(start_paused = true)]
async fn a_switch_on_the_page_is_turned_by_its_name_without_a_thought() {
    let world = World::new();
    let mut team = Team::new(&["open \"Ayarlar\" at \"prefs:root=BATTERY_USAGE&path=POWER_MODE_SPECIFIER_IDENTIFIER\"", "done \"Açık.\""], &["asked"]);
    carry_out(&world, "Güç modunu göster", Vec::new(), &mut team).await;
    let mut nobody = Team::new(&["fail \"asked\""], &["asked"]);
    for (said, is_on) in [("Uyarlanabilir Güç'ü aç", true), ("Uyarlanabilir Güç'ü kapat", false)] {
        let report = carry_out(&world, said, Vec::new(), &mut nobody).await;
        assert_eq!((report.outcome, report.thoughts, world.is_on("Uyarlanabilir Güç")), (told(""), 0, is_on), "{said}");
    }
}

/// "Gönder" is still "Gönder", however it is pressed.
#[tokio::test(start_paused = true)]
async fn what_cannot_be_undone_is_asked_about_when_it_is_pressed_by_voice() {
    let world = World::new();
    let mut team = Team::new(&["open \"mobilesafari\" at \"https://ornek.fi/iletisim\"", "done \"Açık.\""], &["asked"]);
    let report = carry_out(&world, "ornek.fi'deki formu aç", Vec::new(), &mut team).await;
    assert_eq!((report.outcome, world.page().as_str()), (told("Açık."), "form"));
    let mut team = Team::new(&["fail \"Olmadı.\""], &["asked"]);
    carry_out(&world, "Gönder'e bas", Vec::new(), &mut team).await;
    // an empty form does not show that it was sent, so somebody who thinks has a look at it afterwards
    assert_eq!(team.judge.mind.asked.len(), 1);
    assert!(team.claude.asked[0].contains("tap \"Gönder\""), "{}", team.claude.asked[0]);
}

/// What lies where, by the names below the icons.
fn home(world: &World) -> String {
    Layout::read(&world.home()).expect("a home screen").described(&[])
}

const FIRST: &str = "dock: Telefon, Safari\npage 1: a widget, WhatsApp, Mesajlar, Spotify, YouTube, Netflix\npage 2: Notlar, Takvim, Banka, Harita";

/// The model is told what lies where before it is asked for the first time, and has it all sorted with one line.
#[tokio::test(start_paused = true)]
async fn the_home_screen_is_sorted_and_can_be_as_it_was() {
    let (world, said) = (World::new(), "Ana ekranımdaki tüm uygulamaları kategorilere göre ayır ve paketle");
    assert_eq!((lines(said), home(&world).as_str()), (vec!["icons".to_owned()], FIRST));
    let mut team = Team::new(&["icons \"İletişim\" (\"WhatsApp\" \"Mesajlar\") \"Eğlence\" (\"Spotify\" \"YouTube\" \"Netflix\") \"Günlük\" (\"Notlar\" \"Takvim\" \"Banka\" \"Harita\" \"Bilinmeyen\")"], &["asked"]);
    let report = carry_out(&world, said, lines(said), &mut team).await;
    assert_eq!((report.outcome, report.thoughts), (told("Ana ekranını 3 klasöre ayırdım. Beğenmezsen “ana ekranı geri al” de. Bulamadıklarım: Bilinmeyen."), 1));
    assert!(team.claude.asked[0].contains(FIRST) && team.claude.asked[0].contains("only in the App Library: Kitap"), "{}", team.claude.asked[0]);
    assert_eq!(home(&world), "dock: Telefon, Safari\npage 1: a widget, folder \"İletişim\" (WhatsApp, Mesajlar), folder \"Eğlence\" (Spotify, YouTube, Netflix), folder \"Günlük\" (Notlar, Takvim, Banka, Harita)");
    assert_eq!(world.apps().0, HOME);

    let back = carry_out(&world, "Ana ekranı geri al", lines("Ana ekranı geri al"), &mut team).await;
    assert_eq!((back.outcome, back.thoughts, home(&world).as_str()), (told("Ana ekranın eski haline döndü."), 0, FIRST));
    // there is nothing more to undo, which the model has to say
    let mut team = Team { claude: Team::new(&["fail \"Geri alınacak bir şey yok.\""], &[]).claude, ..team };
    assert_eq!(carry_out(&world, "Ana ekranı geri al", lines("Ana ekranı geri al"), &mut team).await.outcome, Outcome::Failed("Geri alınacak bir şey yok.".into()));
}

/// An app installed since the catalog was told is asked for once, then opened; one that does not exist is refused after that one question.
#[tokio::test(start_paused = true)]
async fn an_app_the_catalog_does_not_know_is_asked_for_once() {
    let world = World::new();
    world.install("fi.yeni", "Yeni");
    let mut team = Team::new(&["open \"Yeni\"", "done \"Yeni açık.\""], &["asked"]);
    let report = carry_out(&world, "Yeni'yi aç", Vec::new(), &mut team).await;
    assert_eq!((report.outcome, world.apps().0.as_str(), world.apps_asked()), (told("Yeni açık."), "fi.yeni", 1));
    assert!(report.apps.is_some_and(|apps| apps.iter().any(|app| app.bundle_id == "fi.yeni")));

    let world = World::new();
    let mut team = Team::new(&["open \"Yok\""], &["asked"]);
    team.claude.then(&["open \"Yok\""]);
    team.claude.then(&["fail \"Yok diye bir uygulama yok.\""]);
    let report = carry_out(&world, "Yok'u aç", Vec::new(), &mut team).await;
    assert_eq!((report.outcome, world.apps_asked()), (Outcome::Failed("Yok diye bir uygulama yok.".into()), 1));
}
