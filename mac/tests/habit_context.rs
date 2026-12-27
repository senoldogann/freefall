//! Invented talks, written before the rule: may a way that is known for his words be taken although he has just been told something else?
use freefall::core::habit::{Habit, recall_after};

/// What he asked before, what he heard, what he says now, and the first line of the way that is known for it.
type Case = (&'static str, &'static str, &'static str, &'static str);

const INDEPENDENT: [Case; 40] = [
    ("Londra'da hava nasıl?", "Londra bugün serin.", "Spotify'da çalma listemi aç", r#"open "Spotify""#),
    ("Gölpark'ta yarın yağmur var mı?", "Gölpark yağışlı.", "Kumova'da yarın hava nasıl?", r#"find "Hava Durumu" "Kumova""#),
    ("Sisli Ada kitabını bul.", "Sisli Ada kitaplıkta.", "Kitaplar'da Sarı Yelken'i bul.", r#"find "Kitaplar" "Sarı Yelken""#),
    ("Çınarlı Müze nerede?", "Merkezin kuzeyinde.", "Çınarlı Müze'yi haritada göster.", r#"find "Harita" "Çınarlı Müze""#),
    ("Kuzey parkını göster.", "Kuzey parkı ekranda.", "Fotoğraflar'da lale ara.", r#"find "Fotoğraflar" "lale""#),
    ("Müzik'te Mor Vadi albümünü bul.", "Mor Vadi bulundu.", "Müzik'te Beyaz Vadi albümünü aç.", r#"find "Müzik" "Beyaz Vadi""#),
    ("Serçe hattı kaçta kalkar?", "Öğlen kalkar.", "Pusula uygulamasını açar mısın?", r#"open "Pusula""#),
    ("Deniz feneri nerede?", "Kıyı yolunda.", "Notlar'da Deniz Feneri başlığını ara.", r#"find "Notlar" "Deniz Feneri""#),
    ("Öykünün adı ne?", "Adı Gece Çanı.", "Dosyalar'da Gece Çanı dosyasını göster.", r#"find "Dosyalar" "Gece Çanı""#),
    ("Kumova için tahmini göster.", "Kumova için tahmin açık.", "Kumova için haftalık hava tahminini göster.", r#"find "Hava Durumu" "Kumova""#),
    ("Yeni çizimi bul.", "Kırmızı Uçurtma çizimi açık.", "Hesap Makinesi'ni aç.", r#"open "Hesap Makinesi""#),
    ("Takvimde ne var?", "Çizim saati görünüyor.", "Takvim'de Çömlek Atölyesi etkinliğini bul.", r#"find "Takvim" "Çömlek Atölyesi""#),
    ("Mor Sahne açıldı mı?", "Akşam açılıyor.", "Haritalar'da Mor Sahne'yi bulur musun?", r#"find "Harita" "Mor Sahne""#),
    ("Hangi listeler var?", "Çay Saati ve Yol Türküleri.", "Spotify'da Yol Türküleri listesini göster.", r#"find "Spotify" "Yol Türküleri""#),
    ("Sarı Vapur nerede?", "İskelede.", "Fotoğraflar'da iskele fotoğraflarını bul.", r#"find "Fotoğraflar" "iskele""#),
    ("Çiçek sergisi ne zaman?", "Mart ayında.", "Saat uygulamasına geç.", r#"open "Saat""#),
    ("Bulmaca notlarımı bul.", "Notlar açık.", "Notlar'da Dama Taşı başlığını bul.", r#"find "Notlar" "Dama Taşı""#),
    ("Mavi tiyatro nerede?", "Kıyıda.", "Mavi Tiyatro'nun haritadaki yerini göster.", r#"find "Harita" "Mavi Tiyatro""#),
    ("Bu kuşun adı ne?", "İspinoz.", "Kitaplar'da İspinoz Rehberi'ni ara.", r#"find "Kitaplar" "İspinoz Rehberi""#),
    ("Bir şiir kitabı bul.", "Kum Saati çıktı.", "Hava Durumu uygulamasını aç.", r#"open "Hava Durumu""#),
    ("Ada Göleti'nde hava nasıl?", "Güneşli.", "Ihlamurkent'te bugün hava nasıl?", r#"find "Hava Durumu" "Ihlamurkent""#),
    ("Bu albümün adı ne?", "Kış Sesi.", "Müzik'te Kış Sesi albümünü bul.", r#"find "Müzik" "Kış Sesi""#),
    ("Yelkenli görsellerine bak.", "Bir yelkenli görünüyor.", "Fotoğraflar uygulamasını aç.", r#"open "Fotoğraflar""#),
    ("Notlar'da seramik ara.", "Üç not bulundu.", "Dosyalar'da seramik desenleri dosyasını ara.", r#"find "Dosyalar" "seramik desenleri""#),
    ("Kestane Tepesi'ni göster.", "Haritada açık.", "Kavak Meydanı'nı haritada aç.", r#"find "Harita" "Kavak Meydanı""#),
    ("Dinlediğim bölüm neydi?", "Kum Masalı.", "Podcast'ler uygulamasını aç lütfen.", r#"open "Podcast’ler""#),
    ("Hangi masallar var?", "Öteki Bahçe ve Mavi Kuş.", "Kitaplar'da Öteki Bahçe'yi göster.", r#"find "Kitaplar" "Öteki Bahçe""#),
    ("Sazlık'ta yağış var mı?", "Öğleden sonra var.", "Sazlık'ta cuma günü yağmur var mı?", r#"find "Hava Durumu" "Sazlık""#),
    ("Kayalara giden yolu bul.", "Kıyı yolu önerildi.", "Harita uygulamasını aç.", r#"open "Harita""#),
    ("Hangi taslaklar var?", "Köpük ve Dalgalar.", "Notlar'da Dalgalar taslağını göster.", r#"find "Notlar" "Dalgalar""#),
    ("Bir göl resmi bul.", "Yeşil göl resmi açık.", "Fotoğraflar'da gökkuşağı ara.", r#"find "Fotoğraflar" "gökkuşağı""#),
    ("Gümüş Kule kaçta açılıyor?", "Öğleden sonra.", "Gümüş Kule'yi haritada bul.", r#"find "Harita" "Gümüş Kule""#),
    ("Mavi Dalga albümünü göster.", "Albüm ekranda.", "Dosyalar uygulamasını aç.", r#"open "Dosyalar""#),
    ("Sığlık Plajı rüzgârlı mı?", "Batıdan esiyor.", "Çamlık'ta yarın rüzgâr var mı?", r#"find "Hava Durumu" "Çamlık""#),
    ("Çömlek atölyesini göster.", "Kilden Kuş atölyesi.", "Takvim uygulamasını aç.", r#"open "Takvim""#),
    ("Çınar dergisini bul.", "Kitaplıkta.", "Dosyalar'da Çınar dergisini bul.", r#"find "Dosyalar" "Çınar""#),
    ("Bakır İskele durağını göster.", "Haritada açık.", "Spotify'ı açar mısın?", r#"open "Spotify""#),
    ("Şu notun adı ne?", "Bugün ve Yarın.", "Notlar'da Bugün ve Yarın notunu aç.", r#"find "Notlar" "Bugün ve Yarın""#),
    ("Kayıp Nota'yı bul.", "Albüm göründü.", "Kitaplar'da Kayıp Nota romanını göster.", r#"find "Kitaplar" "Kayıp Nota""#),
    ("Bir şehir görseli göster.", "Sarnıçkent ekranda.", "Sarnıçkent'teki hava tahminini aç.", r#"find "Hava Durumu" "Sarnıçkent""#),
];

const DEPENDENT: [Case; 40] = [
    ("Londra'da bugün hava nasıl?", "Londra'da bugün parçalı bulutlu.", "Yarın hava nasıl?", r#"open "Hava Durumu""#),
    ("Çamlık'ta yağmur var mı?", "Akşama doğru bekleniyor.", "Peki sabah?", r#"open "Hava Durumu""#),
    ("Ihlamur Müzesi nerede?", "Kum Meydanı'nda.", "Oraya yürüyerek kaç dakika sürer?", r#"open "Harita""#),
    ("Sedef Kafe bugün açık mı?", "Akşama kadar açık.", "Yarın saat kaçta açılıyor?", r#"find "Harita" "Köpük Kafe""#),
    ("Ayışığı albümünü bul.", "Ayışığı bulundu.", "Kaç parça var?", r#"open "Müzik""#),
    ("Ada ile Bulut kitaplarını göster.", "Ada solda, Bulut sağda.", "İkincisini aç.", r#"find "Kitaplar" "Ada""#),
    ("Papatya Meydanı'nı göster.", "Haritada açık.", "Yakınında park var mı?", r#"find "Harita" "park""#),
    ("Mor Vadi'nin hava durumuna bak.", "Orada rüzgâr var.", "Hafta sonu da esecek mi?", r#"open "Hava Durumu""#),
    ("Şarkının adını söyle.", "Kırık Düğme.", "Onu Spotify'da bul.", r#"find "Spotify" "Sarı Işık""#),
    ("Bu sergi ne zaman?", "Kış Seramikleri sergisi martta.", "Biletleri nerede?", r#"open "Harita""#),
    ("Gölgeli Köprü'yü haritada aç.", "Köprü açık.", "Buradan oraya nasıl giderim?", r#"open "Harita""#),
    ("Hangi fotoğraflar bulundu?", "Kırmızı lale ile beyaz gül.", "Soldakini göster.", r#"open "Fotoğraflar""#),
    ("Saklı Göl neredeymiş?", "Kavaklı'da.", "Suyu bugün kaç derece?", r#"open "Hava Durumu""#),
    ("Kuş Pazarı ne zaman kuruluyor?", "Hafta içi her sabah.", "Cumartesi de var mı?", r#"open "Takvim""#),
    ("Mavi Ada ve Gümüş Ada albümleri çıktı mı?", "İkisi de kitaplıkta.", "Ötekini de açar mısın?", r#"open "Müzik""#),
    ("Ada Kulesi'ni bul.", "Kule haritada.", "Giriş kaç lira?", r#"open "Harita""#),
    ("Kumova'da kar var mı?", "Bugün kar yok.", "Gece yağacak mı?", r#"open "Hava Durumu""#),
    ("Kitaplıkta hangi dosya var?", "Kıyı Defteri dosyası.", "O dosyayı aç.", r#"find "Dosyalar" "Kent Defteri""#),
    ("Mavi İskele'ye bisikletle kaç dakika?", "Yirmi dakika.", "Yürürsem ne kadar?", r#"open "Harita""#),
    ("Bana iki hikâye bul.", "Ay Pulu ile Göğe Bakış.", "İlkini kitaplıkta göster.", r#"open "Kitaplar""#),
    ("Işık Parkı ve Lale Parkı nerede?", "Biri kuzeyde, biri batıda.", "Hangisi daha yakın?", r#"open "Harita""#),
    ("Cam Bahçe'nin açılışı ne zaman?", "Sabah dokuzda.", "Kapanışı peki?", r#"open "Harita""#),
    ("Turuncu Kıyı albümü var mı?", "Albüm listede.", "Aynı sanatçının başka albümü var mı?", r#"open "Müzik""#),
    ("Ardıçkent'te bugün kaç derece?", "On dört derece.", "Pazartesi kaç derece olacak?", r#"open "Hava Durumu""#),
    ("Kum Saati başlıklı notu ara.", "Not açık.", "İçinde hangi başlıklar var?", r#"open "Notlar""#),
    ("Kuşlu Liman'a otobüs var mı?", "Gri hat oraya gidiyor.", "Son sefer ne zaman?", r#"open "Harita""#),
    ("İki kuleyi haritada göster.", "Duman ve Çan kuleleri.", "Uzun olanı haritada aç.", r#"find "Harita" "Duman""#),
    ("Yağmurlu günler listesini bul.", "Spotify'da açık.", "Listenin en sonundaki ne?", r#"open "Spotify""#),
    ("Hangi atölyelerde yer var?", "Keçe ve çini atölyelerinde.", "Diğerinin saatine bak.", r#"open "Takvim""#),
    ("Sarı Vapur seferini bul.", "İskele on iki görünüyor.", "Dönüşü kaçta?", r#"open "Harita""#),
    ("Bu podcast'in adı ne?", "Tohum Saati.", "Yeni bölümü var mı?", r#"open "Podcast’ler""#),
    ("Kırmızı ve mavi uçurtma resimlerini bul.", "İkisi de ekranda.", "Mavi olanı büyüt.", r#"open "Fotoğraflar""#),
    ("Meydan Tiyatrosu bu gece açık mı?", "Bu gece kapalı.", "Ertesi gün de kapalı mı?", r#"open "Harita""#),
    ("Bu romanın adı neydi?", "Gümüş Sayfa.", "Yazarı kim?", r#"open "Kitaplar""#),
    ("Dutluk'ta hava nasıl?", "Öğle saatleri açık.", "Akşama şemsiye gerekir mi?", r#"open "Hava Durumu""#),
    ("Gümüşburun'da iki koy bul.", "Kırlangıç ve Sazlık koyları.", "İkisi arası kaç kilometre?", r#"open "Harita""#),
    ("Kahverengi albümde hangi şarkılar var?", "Geçit ve Kıyı.", "Sonuncusunu Spotify'da göster.", r#"open "Spotify""#),
    ("Dere Feneri'ne giden patikayı göster.", "Kıyı patikası açık.", "Ters yönde ne kadar sürer?", r#"open "Harita""#),
    ("Lacivert Çatı notunu aç.", "Lacivert Çatı açık.", "Başlığı neydi?", r#"open "Notlar""#),
    ("Sarı Köşk öğleden sonra açık mı?", "Saat dörde kadar.", "Peki ya tatil günleri?", r#"open "Harita""#),
];

/// What he asks after which the way that is known for his words is still taken.
fn taken(cases: &[Case; 40]) -> Vec<&'static str> {
    let is_taken = |&&(asked, answered, now, step): &&Case| {
        let habit = [Habit::new(now, vec![step.to_owned(), "look".to_owned()], jiff::civil::DateTime::default())];
        recall_after(&habit, now, &[], Some((asked, answered))).is_some()
    };
    cases.iter().filter(is_taken).map(|&(_, _, now, _)| now).collect()
}

#[test]
fn what_stands_for_itself_keeps_its_way() {
    assert_eq!(taken(&INDEPENDENT).len(), INDEPENDENT.len());
}

/// Of the first nothing shows that a name was said before, and the second finds what it names.
#[test]
fn what_needs_the_talk_before_is_thought_about() {
    assert_eq!(taken(&DEPENDENT), ["Kaç parça var?", "Yakınında park var mı?"]);
}

/// Ways as they are learned, each after a talk that has nothing to do with it.
#[test]
fn an_unrelated_talk_preserves_the_whole_learned_way() {
    // Earlier question and answer, new request, learned pattern (None = literal request), stored steps.
    type Way = (&'static str, &'static str, &'static str, Option<&'static str>, &'static [&'static str]);
    let cases: [Way; 20] = [
        ("Hangi kuşu gördük?", "Bir saka.", "App Store'da Çizgi Kutusu sayfasını aç", Some("App Store'da * sayfasını aç"),
            &[r#"find "App Store" "*1""#, r#"tap "*1""#]),
        ("Kumova'da hava nasıl?", "Bugün yağmurlu.", "Spotify'da İnci Dalgası çal", Some("Spotify'da * çal"),
            &[r#"find "Spotify" "*1""#, r#"tap "Oynat""#]),
        ("Çorbanın içinde ne var?", "Mercimek var.", "Safari'de okuma listemi aç", None,
            &[r#"open "Safari""#, r#"tap "Yer İmleri""#, r#"tap "Okuma Listesi""#]),
        ("Serginin ismi neydi?", "Kâğıt Gemiler.", "Ekran kaç dakikada kilitleniyor", None,
            &[r#"open "Ayarlar""#, r#"tap "Ekran ve Parlaklık""#, r#"answer value of "Otomatik Kilit""#]),
        ("İlkbahar kaç ay sürer?", "Üç ay.", "Karanlık modu aç", None,
            &[r#"open "Ayarlar""#, r#"tap "Ekran ve Parlaklık""#, r#"tap "Koyu""#]),
        ("Gölde hangi kuşlar var?", "Ördekler var.", "Pil sayfasını aç", None,
            &[r#"open "Ayarlar""#, r#"tap "Pil""#]),
        ("Kaç taş kaldı?", "Yedi.", "Haritalar'da Gümüş İskele'yi göster", Some("Haritalar'da *'yi göster"),
            &[r#"open "Harita" at "maps://?q=*1""#, "look"]),
        ("Köknar yaprak döker mi?", "Kışın yeşil kalır.", "Örnek derginin arşivini göster", None,
            &[r#"open "Safari" at "https://example.invalid/dergi""#, r#"tap "Arşiv""#]),
        ("Günler ne zaman uzar?", "Kış gündönümünden sonra.", "Notlar'da Çizim Defteri notunu aç", Some("Notlar'da * notunu aç"),
            &[r#"find "Notlar" "*1""#, r#"tap "*1""#]),
        ("Ayın şekli neye benziyor?", "Hilale.", "Çizim uygulamasında kılavuz çizgilerini aç", None,
            &[r#"open "Çizim""#, r#"tap "Görünüm""#, r#"set "Kılavuz Çizgileri" 1"#]),
        ("Kaç çeşit lale var?", "Sergide üç çeşit var.", "Kitaplar'da yazı boyutunu büyüt", None,
            &[r#"open "Kitaplar""#, r#"tap "Görünüm""#, r#"tap "Yazıyı Büyüt""#]),
        ("Orkestra kaç dakika çaldı?", "Yirmi dakika.", "Fotoğraflar'da favorilerimi göster", None,
            &[r#"open "Fotoğraflar""#, r#"tap "Albümler""#, r#"tap "Favoriler""#]),
        ("Hangi renkleri karıştırdık?", "Sarıyla maviyi.", "Podcast'lerde Uzay Tohumu bölümünü bul", Some("Podcast'lerde * bölümünü bul"),
            &[r#"find "Podcast’ler" "*1""#, r#"tap "*1""#, "look"]),
        ("Deniz neden dalgalı?", "Rüzgâr var.", "Takvim'de aylık görünüme geç", None,
            &[r#"open "Takvim""#, r#"tap "Görünüm""#, r#"tap "Ay""#]),
        ("Kavanozun içinde ne var?", "Kuru fasulye.", "Bulmaca uygulamasında ses efektlerini kapat", None,
            &[r#"open "Bulmaca""#, r#"tap "Ayarlar""#, r#"set "Ses Efektleri" 0"#]),
        ("Yelkenli nerede?", "Gölün ortasında.", "Sözlükte çömlek kelimesini ara", Some("Sözlükte * kelimesini ara"),
            &[r#"open "Sözlük""#, r#"tap "Arama""#, r#"type "Sözcük" "*1""#, "look"]),
        ("Köprü hangi malzemeden?", "Taştan.", "Örnek müzenin sergiler sayfasını aç", None,
            &[r#"open "Safari" at "https://example.invalid/muze""#, r#"tap "Sergiler""#]),
        ("Sis akşama dağılır mı?", "Akşama doğru dağılır.", "Dosyalar'da İplik Desenleri klasörünü aç", Some("Dosyalar'da * klasörünü aç"),
            &[r#"find "Dosyalar" "*1""#, r#"tap "*1""#]),
        ("Kaç uçurtma havalandı?", "Dört.", "Müzik uygulamasında albümlerimi göster", None,
            &[r#"open "Müzik""#, r#"tap "Kitaplık""#, r#"tap "Albümler""#]),
        ("Atölyenin konusu ne?", "Kilden çanak yapmak.", "YouTube'da Kağıt Yelken videosunu aç", Some("YouTube'da * videosunu aç"),
            &[r#"find "YouTube" "*1""#, r#"tap "*1""#]),
    ];

    let mut changed = Vec::new();
    for (asked, answered, now, pattern, steps) in cases {
        let habit = [Habit::new(pattern.unwrap_or(now), steps.iter().map(|line| (*line).to_owned()).collect(), jiff::civil::DateTime::default())];
        let known = recall_after(&habit, now, &[], None).unwrap_or_else(|| panic!("no learned way for fixture: {now}"));
        if recall_after(&habit, now, &[], Some((asked, answered))).as_ref() != Some(&known) {
            changed.push((asked, answered, now));
        }
    }
    assert!(changed.is_empty(), "unrelated talk changed these learned ways: {changed:?}");
}

/// The other side: these may be about what was named.
#[test]
fn an_unnamed_question_after_a_named_place_is_not_taken() {
    let cases: [(&str, &str, &str, &[&str]); 2] = [
        ("Kavakburnu'nda bu sabah hava nasıldı?", "Sabah hava güneşliydi.", "Bu akşam kaç derece olacak?",
            &[r#"open "Hava Durumu""#, "look"]),
        ("Kum Kulesi'ne giden yolu bul.", "Kum Kulesi haritada açık.", "Otobüsle ne kadar sürüyor?",
            &[r#"open "Harita""#, "look"]),
    ];
    for (asked, answered, now, steps) in cases {
        let habit = [Habit::new(now, steps.iter().map(|line| (*line).to_owned()).collect(), jiff::civil::DateTime::default())];
        assert!(recall_after(&habit, now, &[], None).is_some(), "no learned way for fixture: {now}");
        assert_eq!(recall_after(&habit, now, &[], Some((asked, answered))), None, "context-dependent question took a learned way: {now}");
    }
}

/// Who chooses one of several means those that were just named, in the settings as well.
#[test]
fn an_ordinal_settings_question_is_not_taken() {
    let now = "İkincisinin değeri ne?";
    let steps = [r#"open "Ayarlar""#, r#"tap "Ekran ve Parlaklık""#, r#"answer value of "Metin Puntosu""#];
    let habit = [Habit::new(now, steps.iter().map(|line| (*line).to_owned()).collect(), jiff::civil::DateTime::default())];
    let before = ("Metin Puntosu ve Otomatik Kilit ayarlarını göster.", "Metin Puntosu birinci, Otomatik Kilit ikinci.");
    assert!(recall_after(&habit, now, &[], None).is_some(), "no learned way for fixture: {now}");
    assert_eq!(recall_after(&habit, now, &[], Some(before)), None, "ordinal settings question took a learned way: {now}");
}

/// The same question by the link that is learned for it.
#[test]
fn an_unrelated_talk_keeps_the_link_into_the_settings() {
    let now = "Ekran kaç dakikada kilitleniyor";
    let steps = [r#"open "Ayarlar" at "prefs:root=DISPLAY""#, r#"answer value of "Otomatik Kilit""#];
    let habit = [Habit::new(now, steps.iter().map(|line| (*line).to_owned()).collect(), jiff::civil::DateTime::default())];
    let before = ("Çömlek sergisinin adı neydi?", "Kilden Kuşlar.");
    let known = recall_after(&habit, now, &[], None).expect("fixture has a learned way");
    assert_eq!(recall_after(&habit, now, &[], Some(before)), Some(known));
}
