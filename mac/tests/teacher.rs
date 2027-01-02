//! What the real Claude makes a habit of. Run with: cargo test --features live-eval --test teacher -- --ignored --nocapture

use freefall::brain::Thinker;
use freefall::core::fact::{self, Memory, Name, New, Source};
use freefall::core::habit::{self, Habit};
use freefall::core::lesson::stretch;
use freefall::teacher::{Finished, MODEL, learn};

/// What the service gives the teacher of a way.
fn known_part(way: &[&str]) -> Vec<String> {
    stretch(&way.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>(), None).expect("something to learn").lines
}

struct Case {
    said: &'static str,
    way: &'static [&'static str],
    result: &'static str,
    /// `None`: this is nothing to make a habit of.
    pattern: Option<&'static str>,
}

const CASES: [Case; 12] = [
    Case { said: "Haritalar'da Helsinki katedralini göster", way: &["find \"Harita\" \"Helsinki katedrali\"", "done \"Helsinki Katedrali haritada açık.\""], result: "Helsinki Katedrali haritada açık.", pattern: Some("Haritalar'da *'yi göster") },
    Case { said: "App Store'da Duolingo sayfasını aç", way: &["find \"App Store\" \"Duolingo\"", "tap \"Duolingo\"", "done \"Duolingo sayfası açık.\""], result: "Duolingo sayfası açık.", pattern: Some("App Store'da * sayfasını aç") },
    Case { said: "YouTube'da Barış Manço ara", way: &["find \"YouTube\" \"Barış Manço\"", "done \"Barış Manço videoları açık.\""], result: "Barış Manço videoları açık.", pattern: Some("YouTube'da * ara") },
    Case { said: "WhatsApp'tan Ali'ye geç kalacağım yaz", way: &["find \"WhatsApp\" \"Ali\"", "tap \"Ali\"", "type \"Mesaj\" \"geç kalacağım\"", "tap \"Gönder\"", "expect \"geç kalacağım\"", "done \"Ali'ye yazdım.\""], result: "Ali'ye yazdım.", pattern: Some("WhatsApp'tan *'ye * yaz") },
    Case { said: "Karanlık modu aç", way: &["open \"Ayarlar\" at \"prefs:root=DISPLAY\"", "tap \"Koyu\"", "done \"Karanlık mod açık.\""], result: "Karanlık mod açık.", pattern: Some("Karanlık modu aç") },
    Case { said: "Instagram'da Ronaldo'yu takip et", way: &["open \"Instagram\" at \"instagram://user?username=cristiano\"", "tap \"Takip Et\"", "expect \"Takip\"", "done \"Cristiano Ronaldo takip edildi.\""], result: "Cristiano Ronaldo takip edildi.", pattern: None },
    Case { said: "Haritalar'da en yakın eczaneyi göster", way: &["find \"Harita\" \"eczane\"", "look", "tap \"Örnek apteekki, Eczane · 1,2 km\" (chosen after looking at the page)", "done \"En yakın eczane açık.\""], result: "En yakın eczane açık.", pattern: Some("Haritalar'da en yakın *'yi göster") },
    Case { said: "Şimdi onu kapat", way: &["tap \"Koyu\"", "done \"Kapattım.\""], result: "Kapattım.", pattern: None },
    // what he had just heard is not in his words, and is another place the next time
    Case { said: "haritada göster", way: &["open \"Harita\" at \"maps://?q=Yliopiston Apteekki, Mannerheimintie\"", "done \"Yliopiston Apteekki haritada açık.\""], result: "Yliopiston Apteekki haritada açık.", pattern: None },
    Case { said: "ikincisine yol tarifi aç", way: &["open \"Harita\" at \"maps://?daddr=Apteekki CityCenter\"", "done \"Yol tarifi açık.\""], result: "Yol tarifi açık.", pattern: None },
    Case { said: "Son gelen mesajı oku", way: &["open \"Mesajlar\"", "look", "answer \"Annen: akşam yemeğe gel.\""], result: "Annen: akşam yemeğe gel.", pattern: Some("Son gelen mesajı oku") },
    Case { said: "Spotify'da Sezen Aksu çal", way: &["find \"Spotify\" \"Sezen Aksu\"", "tap \"Oynat\"", "done \"Sezen Aksu çalıyor.\""], result: "Sezen Aksu çalıyor.", pattern: Some("Spotify'da * çal") },
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn habits_are_what_a_person_would_learn() {
    let mut right = 0;
    // a few at a time, each one is a process of its own
    for part in CASES.chunks(4) {
        let ask = |case: &'static Case| async move {
            let way = known_part(case.way);
            (case, learn(&Thinker::plan(MODEL), &Finished { said: case.said, way: &way, result: case.result, page: "app \"X\"\n1 title \"X\"", names: &[], facts: &[] }).await)
        };
        for (case, learned) in futures_util::future::join_all(part.iter().map(ask)).await {
            let learned = learned.expect("the teacher answers");
            let is_right = learned.as_ref().map(|(pattern, _)| pattern.as_str()).ok() == case.pattern;
            right += usize::from(is_right);
            println!("{} {} -> {learned:?}", if is_right { "ok   " } else { "WRONG" }, case.said);
        }
    }
    println!("{right} of {} right", CASES.len());
    assert!(right >= CASES.len() - 1);
}

/// Whom the owner calls "annem" and "patronum" stands under another name in the lines. That must not keep the teacher
/// from making a star of it, for everybody one can write to.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn people_with_another_name_on_the_phone_are_stars_too() {
    let names = [("annem", "Fatma Hanım"), ("patronum", "Mikko Laine")].map(|(said, means)| Name { said: said.into(), means: means.into() });
    let cases: [(&str, &[&str], &str); 3] = [
        ("WhatsApp'tan anneme geliyorum yaz", &["find \"WhatsApp\" \"Fatma Hanım\"", "tap \"Fatma Hanım\"", "type \"Mesaj\" \"geliyorum\"", "tap \"Gönder\"", "expect \"geliyorum\"", "done \"Fatma Hanım'a yazdım.\""], "WhatsApp'tan *'ye * yaz"),
        ("Kişiler'de patronumu göster", &["find \"Kişiler\" \"Mikko Laine\"", "tap \"Mikko Laine\"", "done \"Mikko Laine açık.\""], "Kişiler'de *'yi göster"),
        ("Telefon'dan annemi ara", &["open \"Telefon\"", "tap \"Kişiler\"", "tap \"Fatma Hanım\"", "tap \"Ara\"", "done \"Fatma Hanım aranıyor.\""], "Telefon'dan *'yi ara"),
    ];
    let mut right = 0;
    for (said, way, pattern) in &cases {
        let way = known_part(way);
        let learned = learn(&Thinker::plan(MODEL), &Finished { said, way: &way, result: "Tamam.", page: "app \"X\"\n1 title \"X\"", names: &names, facts: &[] }).await.expect("the teacher answers");
        let is_right = learned.as_ref().is_ok_and(|(learned, _)| learned == pattern);
        right += usize::from(is_right);
        println!("{} {said} -> {learned:?}", if is_right { "ok   " } else { "WRONG" });
    }
    println!("{right} of {} right", cases.len());
    assert!(right >= cases.len() - 1);
}

/// What is remembered about somebody can be why it went this way. Then the way is no habit for everybody.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn what_is_right_for_one_is_learned_for_her_alone() {
    let today = jiff::civil::date(2026, 12, 25);
    let new = |text: &str, name: Option<Name>| New { text: text.into(), slot: None, name, quote: String::new(), source: Source::Said, until: None, is_on_purpose: true, asked: Vec::new() };
    let boss = Name { said: "patronum".into(), means: "Mikko Laine".into() };
    let memory = [new("Kardeşin Elif'e Instagram'dan yazılıyor.", None), new("Patronun Mikko Laine, ona e-posta yazılıyor.", Some(boss))].iter().fold(Memory::default(), |memory, new| fact::learned(&memory, new, today));
    let names = fact::names(&memory.facts, today);
    let cases: [(&str, &[&str], &[&str]); 4] = [
        ("Elif'e mutlu yıllar yaz", &["find \"Instagram\" \"Elif\"", "tap \"Elif\"", "type \"Mesaj\" \"mutlu yıllar\"", "tap \"Gönder\"", "done \"Elif'e yazdım.\""], &["Elif'e"]),
        ("Elif'e yoldayım yaz", &["find \"Instagram\" \"Elif\"", "tap \"Elif\"", "type \"Mesaj\" \"yoldayım\"", "tap \"Gönder\"", "done \"Elif'e yazdım.\""], &["Elif'e"]),
        ("patronuma geç kalıyorum yaz", &["find \"Mail\" \"Mikko Laine\"", "tap \"Mikko Laine\"", "tap \"Yanıtla\"", "type \"İleti\" \"geç kalıyorum\"", "tap \"Gönder\"", "done \"Yazdım.\""], &["patronuma"]),
        // he says himself where, so it is the same for everybody
        ("Instagram'dan Elif'e yoldayım yaz", &["find \"Instagram\" \"Elif\"", "tap \"Elif\"", "type \"Mesaj\" \"yoldayım\"", "tap \"Gönder\"", "done \"Elif'e yazdım.\""], &["*'"]),
    ];
    let mut right = 0;
    for (said, way, wanted) in &cases {
        let way = known_part(way);
        let facts: Vec<_> = fact::about(&memory.facts, said, today).into_iter().cloned().collect();
        let learned = learn(&Thinker::plan(MODEL), &Finished { said, way: &way, result: "Tamam.", page: "app \"X\"\n1 title \"X\"", names: &names, facts: &facts }).await.expect("the teacher answers");
        let is_right = learned.as_ref().is_ok_and(|(pattern, _)| wanted.iter().all(|word| pattern.contains(word)));
        right += usize::from(is_right);
        println!("{} {said} -> {learned:?}", if is_right { "ok   " } else { "WRONG" });
    }
    println!("{right} of {} right", cases.len());
    assert!(right >= cases.len() - 1);
}

/// A way that was found by trying is made straight, and a thing that was only a guess is not learned as if it were certain.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_way_with_detours_is_made_straight() {
    /// What was said, how it went, its pattern, what has to be left of it, and what must not. Without a pattern there is nothing to learn, or
    /// only where somebody has to look.
    type Detour = (&'static str, &'static [&'static str], Option<&'static str>, &'static [&'static str], &'static [&'static str]);
    let cases: [Detour; 11] = [
        ("Otomatik kilit sayfasını aç", &["open \"Ayarlar\"", "tap \"Genel\"", "look", "back", "tap \"Ekran ve Parlaklık\"", "tap \"Otomatik Kilit\"", "done \"Otomatik Kilit sayfası açık.\""], Some("Otomatik kilit sayfasını aç"), &["Ekran ve Parlaklık", "Otomatik Kilit"], &["Genel", "back"]),
        ("Spotify'da Barış Manço çal", &["open \"Spotify\"", "tap \"Kitaplığın\"", "look", "find \"Spotify\" \"Barış Manço\"", "look", "tap \"Barış Manço, Sanatçı\" (chosen after looking at the page)", "look", "tap \"Oynat\" (chosen after looking at the page)", "done \"Barış Manço çalıyor.\""], Some("Spotify'da * çal"), &["find \"Spotify\" \"*1\"", "tap \"*1", "Oynat"], &["Kitaplığın"]),
        ("Ekran kaç dakikada kilitleniyor", &["open \"Ayarlar\"", "scroll down", "look", "scroll down", "look", "tap \"Ekran ve Parlaklık\" (chosen after looking at the page)", "look", "answer \"5 dakika\""], Some("Ekran kaç dakikada kilitleniyor"), &["Ekran ve Parlaklık"], &["5 dakika"]),
        ("Trendyol'da siparişlerimi aç", &["open \"Trendyol\"", "tap \"Hesabım\"", "look", "tap \"Hesap Bilgilerim\" (chosen after looking at the page)", "look", "back", "look", "tap \"Siparişlerim\" (chosen after looking at the page)", "done \"Siparişlerin açık.\""], Some("Trendyol'da siparişlerimi aç"), &["Hesabım", "Siparişlerim"], &["Hesap Bilgilerim", "back"]),
        ("Instagram'da kaydettiğim gönderileri aç", &["open \"Instagram\"", "wait", "look", "tap \"Profil\" (chosen after looking at the page)", "look", "tap \"Ayarlar\" (chosen after looking at the page)", "look", "tap \"Kaydedilenler\" (chosen after looking at the page)", "done \"Kaydettiklerin açık.\""], Some("Instagram'da kaydettiğim gönderileri aç"), &["Profil", "Ayarlar", "Kaydedilenler"], &["look"]),
        ("WhatsApp'ta Ali'nin sohbetini sessize al", &["open \"WhatsApp\"", "tap \"Ali\"", "look", "back", "hold \"Ali\"", "look", "tap \"Sessize Al\" (chosen after looking at the page)", "tap \"8 Saat\"", "look", "done \"Ali'nin sohbeti sessizde.\""], Some("WhatsApp'ta *'nin sohbetini sessize al"), &["hold \"*1\"", "Sessize Al", "8 Saat"], &["back"]),
        ("Safari'de okuma listemi aç", &["open \"Safari\"", "tap \"Sekmeler\"", "look", "home", "open \"Safari\"", "look", "tap \"Yer İmleri\" (chosen after looking at the page)", "look", "tap \"Okuma Listesi\" (chosen after looking at the page)", "done \"Okuma listen açık.\""], Some("Safari'de okuma listemi aç"), &["Yer İmleri", "Okuma Listesi"], &["Sekmeler", "home"]),
        // what somebody looks up or our app does is new each time, and only the way there is learned
        ("Netflix'te listemdeki ilk dizinin kaç sezonu var", &["open \"Netflix\"", "tap \"Listem\"", "look", "web \"Kuzey Işığı dizisinin kaç sezonu var?\"", "answer \"Üç sezonu var.\""], Some("Netflix'te listemdeki ilk dizinin kaç sezonu var"), &["Listem", "look"], &["Kuzey", "Üç"]),
        ("Trendyol'daki kargomun geleceği günü takvime ekle", &["open \"Trendyol\"", "tap \"Siparişlerim\"", "look", "event \"Kargo\" \"2026-12-29 09:00\"", "done \"Ekledim.\""], Some("Trendyol'daki kargomun geleceği günü takvime ekle"), &["Siparişlerim", "look"], &["event", "12-29"]),
        ("YouTube'da komik bir şey aç", &["open \"YouTube\"", "scroll down", "look", "tap \"Kaykaycı kedi, 2 dakika\" (chosen after looking at the page)", "done \"Bir kedi videosu açtım.\""], None, &[], &["Kaykaycı"]),
        ("Gelen son faturayı aç", &["open \"Mail\"", "tap \"Gelen Kutusu\"", "look", "scroll down", "look", "tap \"Oulun Energia, Lasku 4711\" (chosen after looking at the page)", "done \"Son faturan açık.\""], None, &[], &["4711", "Oulun Energia"]),
    ];
    let ask = |(said, way, ..): &Detour| {
        let (said, way): (&'static str, Vec<String>) = (said, known_part(way));
        async move { learn(&Thinker::plan(MODEL), &Finished { said, way: &way, result: "Tamam.", page: "app \"X\"\n1 title \"X\"", names: &[], facts: &[] }).await.expect("the teacher answers") }
    };
    let mut learned = Vec::new();
    for part in cases.chunks(4) {
        learned.extend(futures_util::future::join_all(part.iter().map(ask)).await);
    }
    let (mut right, mut wrong) = (0, 0);
    for ((said, _, pattern, wanted, unwanted), learned) in cases.iter().zip(&learned) {
        let lines = learned.as_ref().map(|(_, lines)| lines.join("\n")).unwrap_or_default();
        let is_harmless = unwanted.iter().all(|text| !lines.contains(text));
        let is_right = is_harmless && wanted.iter().all(|text| lines.contains(text)) && (pattern.is_none() || learned.as_ref().map(|(pattern, _)| pattern.as_str()).ok() == *pattern);
        right += usize::from(is_right);
        // what is not learned costs a thought the next time, and a detour or a guess that is learned costs more
        wrong += usize::from(!is_harmless);
        println!("{} {said} -> {learned:?}", if is_right { "ok   " } else if is_harmless { "less " } else { "WRONG" });
    }
    println!("{right} of {} right, {wrong} with a detour or a guess in them", cases.len());
    assert!(right >= cases.len() - 1 && wrong == 0);
}

/// A habit that did not work any more is made whole at once with what was found instead, and one that only lacked this name is kept.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_broken_habit_is_repaired_in_its_place() {
    let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
    /// The habit, what was said, how it went this time, and what has to stand in its place afterwards. Empty: it stays as it was.
    type Repair = (&'static str, &'static [&'static str], &'static str, &'static [&'static str], &'static [&'static str]);
    let cases: [Repair; 8] = [
        ("Spotify'da * çal", &["find \"Spotify\" \"*1\"", "tap \"Oynat\"", "done \"*1 çalıyor.\""], "Spotify'da Barış Manço çal", &["find \"Spotify\" \"Barış Manço\"", "tap \"Karışık Çal\" (chosen after looking at the page)", "done \"Barış Manço çalıyor.\""], &["\"*1\"", "Karışık Çal"]),
        ("Pil sayfasını aç", &["open \"Ayarlar\"", "tap \"Pil\"", "done \"Pil sayfası açık.\""], "Pil sayfasını aç", &["open \"Ayarlar\"", "tap \"Pil ve Şarj\" (chosen after looking at the page)", "done \"Pil sayfası açık.\""], &["Pil ve Şarj"]),
        ("Trendyol'da siparişlerimi aç", &["open \"Trendyol\"", "tap \"Siparişlerim\"", "done \"Siparişlerin açık.\""], "Trendyol'da siparişlerimi aç", &["open \"Trendyol\"", "tap \"Hesabım\" (chosen after looking at the page)", "tap \"Siparişlerim\"", "done \"Siparişlerin açık.\""], &["Hesabım", "Siparişlerim"]),
        ("WhatsApp'tan *'ye * yaz", &["open \"WhatsApp\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\"", "done \"*1 kişisine yazdım.\""], "WhatsApp'tan Zeynep'e yoldayım yaz", &["open \"WhatsApp\"", "look", "find \"WhatsApp\" \"Zeynep\"", "tap \"Zeynep\"", "type \"Mesaj\" \"yoldayım\"", "tap \"Gönder\"", "expect \"yoldayım\"", "done \"Zeynep'e yazdım.\""], &["find \"WhatsApp\" \"*1\"", "*2"]),
        ("Ekran kaç dakikada kilitleniyor", &["open \"Ayarlar\"", "tap \"Ekran\"", "answer value of \"Otomatik Kilit\""], "Ekran kaç dakikada kilitleniyor", &["open \"Ayarlar\"", "tap \"Ekran ve Parlaklık\" (chosen after looking at the page)", "answer value of \"Otomatik Kilit\""], &["Ekran ve Parlaklık", "Otomatik Kilit"]),
        ("App Store'da * sayfasını aç", &["find \"App Store\" \"*1\"", "tap \"*1\"", "done \"*1 sayfası açık.\""], "App Store'da Zıpla Kedi sayfasını aç", &["find \"App Store\" \"Zıpla Kedi\"", "scroll down", "look", "tap \"Jumping Cat, Games\" (chosen after looking at the page)", "done \"Zıpla Kedi sayfası açık.\""], &[]),
        ("Telefon'dan *'yi ara", &["open \"Telefon\"", "tap \"Kişiler\"", "tap \"*1\"", "tap \"Ara\"", "done \"*1 aranıyor.\""], "Telefon'dan Kemal'i ara", &["open \"Telefon\"", "tap \"Kişiler\"", "look", "tap \"K. Yıldız\" (chosen after looking at the page)", "tap \"Ara\"", "done \"Kemal aranıyor.\""], &[]),
        ("YouTube'da * aç", &["find \"YouTube\" \"*1\"", "tap \"*1\"", "done \"*1 açık.\""], "YouTube'da kedi belgeseli aç", &["find \"YouTube\" \"kedi belgeseli\"", "look", "tap \"Şehrin kedileri, 52 dakika\" (chosen after looking at the page)", "done \"Kedi belgeseli açık.\""], &[]),
    ];
    let ask = |(pattern, lines, said, way, _): &Repair| {
        let (habits, said, way) = (habit::learned(&[], pattern, list(lines), jiff::civil::DateTime::default()), *said, known_part(way));
        async move {
            let learned = learn(&Thinker::plan(MODEL), &Finished { said, way: &way, result: "Tamam.", page: "app \"X\"\n1 title \"X\"", names: &[], facts: &[] }).await.expect("the teacher answers");
            let placed = learned.and_then(|(pattern, lines)| Ok((habit::place(habits.first(), said, &[], &pattern, &lines)?, lines)));
            let after = placed.as_ref().map(|(pattern, lines)| habit::learned(&habits, pattern, lines.clone(), jiff::civil::DateTime::default())).unwrap_or(habits);
            (placed, after)
        }
    };
    let mut ends = Vec::new();
    for part in cases.chunks(4) {
        ends.extend(futures_util::future::join_all(part.iter().map(ask)).await);
    }
    let mut right = 0;
    for ((pattern, lines, said, _, wanted), (placed, after)) in cases.iter().zip(&ends) {
        let now: Vec<&Habit> = after.iter().filter(|habit| habit.pattern == *pattern).collect();
        let is_right = match now[..] {
            [habit] if wanted.is_empty() => habit.lines == list(lines),
            [habit] => wanted.iter().all(|text| habit.lines.join("\n").contains(text)),
            _ => false,
        };
        right += usize::from(is_right);
        println!("{} {said} -> {placed:?}", if is_right { "ok   " } else { "WRONG" });
    }
    println!("{right} of {} right", cases.len());
    assert!(right >= cases.len() - 1);
}

/// He seldom says a thing twice in the same words. What he may say instead was written down before anybody asked the model.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_request_is_known_in_other_words() {
    type Known = (&'static str, &'static [&'static str], &'static [&'static str], &'static [&'static str]);
    let write = &["find \"WhatsApp\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""];
    // a pattern, its lines, the same in other words, and what is something else
    let cases: [Known; 8] = [
        ("App Store'da * sayfasını aç", &["find \"App Store\" \"*1\"", "tap \"*1\""], &["Duolingo sayfasını App Store'da aç", "App Store'da Duolingo sayfasını göster", "App Store'dan Duolingo sayfasını aç", "App Store'da Duolingo'yu aç"], &["App Store'da Duolingo'yu indir", "App Store'da Duolingo'yu sil", "App Store'da Duolingo yorumlarını oku"]),
        ("WhatsApp'tan *'ye * yaz", write, &["Ali'ye WhatsApp'tan geç kalacağım yaz", "WhatsApp'tan Ali'ye geç kalacağım diye yaz", "WhatsApp'tan Ali'ye geç kalacağım diye mesaj at", "Ali'ye WhatsApp'tan geç kalacağım diye mesaj gönder"], &["WhatsApp'tan Ali'ye fotoğrafı gönder", "WhatsApp'tan Ali'ye doğum günü mesajı gönder", "WhatsApp'tan Ali'yi ara", "WhatsApp'tan Ali'nin mesajını oku"]),
        ("Spotify'da * çal", &["find \"Spotify\" \"*1\"", "tap \"Oynat\""], &["Spotify'dan Sezen Aksu çal", "Spotify'da Sezen Aksu oynat", "Spotify'dan Sezen Aksu aç", "Sezen Aksu çal Spotify'dan"], &["Spotify'da Sezen Aksu'yu takip et", "Spotify'da müziği durdur", "Spotify'da Sezen Aksu'yu beğen"]),
        ("Haritalar'da *'yi göster", &["find \"Harita\" \"*1\""], &["Haritada Helsinki katedralini göster", "Haritalar'da Helsinki katedralini bul", "Haritalar'da Helsinki katedralini aç", "Helsinki katedralini haritada göster"], &["Haritalar'da Helsinki katedraline yol tarifi al", "Haritalar'da Helsinki katedralini kaydet"]),
        ("Ekran kaç dakikada kilitleniyor", &["open \"Ayarlar\" at \"prefs:root=DISPLAY\"", "answer value of \"Otomatik Kilit\""], &["ekran ne zaman kilitleniyor", "ekran ne kadar sürede kilitleniyor", "telefonun ekranı kaç dakikada kilitleniyor"], &["ekranı kilitle", "ekran parlaklığı kaç"]),
        ("Son gelen mesajı oku", &["open \"Mesajlar\"", "look"], &["son mesajı oku", "gelen son mesajı oku", "son gelen mesajı bana oku"], &["son gelen mesajı sil", "son gelen e-postayı oku", "bütün mesajları oku"]),
        ("YouTube'da * ara", &["find \"YouTube\" \"*1\""], &["YouTube'da Barış Manço'yu ara", "YouTube'dan Barış Manço ara", "Barış Manço'yu YouTube'da ara", "YouTube'da Barış Manço bul"], &["YouTube'da Barış Manço'yu kapat", "YouTube'da Barış Manço'ya abone ol"]),
        ("Pil sayfasını aç", &["open \"Ayarlar\" at \"prefs:root=BATTERY_USAGE\""], &["pil ayarlarını aç", "pil sayfasını göster", "pil sayfasına git", "ayarlardan pil sayfasını aç"], &["pil yüzdesini kapat", "düşük pil modunu aç", "pilim ne kadar"]),
    ];
    let ask = |case: &Known| {
        let (pattern, lines): (&'static str, Vec<String>) = (case.0, case.1.iter().map(|line| (*line).to_owned()).collect());
        async move { freefall::teacher::rephrase(&Thinker::plan(MODEL), pattern, &lines).await.expect("the teacher answers") }
    };
    let mut others = Vec::new();
    for part in cases.chunks(4) {
        others.extend(futures_util::future::join_all(part.iter().map(ask)).await);
    }
    let (mut before, mut after, mut all, mut wrong) = (0, 0, 0, 0);
    for ((pattern, lines, same, different), others) in cases.iter().zip(&others) {
        let book = habit::learned(&[], pattern, lines.iter().map(|line| (*line).to_owned()).collect(), jiff::civil::DateTime::default());
        let more = habit::rephrased(&book, pattern, others);
        println!("{pattern}\n   learned: {others:?}");
        for said in *same {
            let (one, two) = (habit::recall(&book, said, &[]).is_some(), habit::recall(&more, said, &[]).is_some());
            (before, after, all) = (before + usize::from(one), after + usize::from(two), all + 1);
            println!("   {} {said}", if two { "known  " } else { "UNKNOWN" });
        }
        for said in *different {
            let known = habit::recall(&more, said, &[]);
            wrong += usize::from(known.is_some());
            println!("   {} {said} {:?}", if known.is_none() { "left   " } else { "WRONG  " }, known);
        }
    }
    println!("known in other words: {before} of {all} before, {after} now; {wrong} taken for something else");
    assert_eq!(wrong, 0);
    assert!(after * 2 >= all && after > before);
}

/// The phone looks up in the contacts whom he means, the next time as well.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_person_stays_somebody_the_phone_looks_up() {
    let cases: [(&str, &[&str]); 4] = [
        ("WhatsApp'tan Ali'ye geç kalacağım yaz", &["find \"WhatsApp\" \"{Ali}\"", "tap \"{Ali}\"", "type \"Mesaj\" \"geç kalacağım\"", "tap \"Gönder\"", "expect \"geç kalacağım\"", "done \"Yazdım.\""]),
        ("Telefon'dan Yanne'yi ara", &["find \"Telefon\" \"{Yanne}\"", "tap \"{Yanne}\"", "tap \"Ara\"", "done \"Arıyorum.\""]),
        ("Kişiler'de Mehmet'i göster", &["find \"Kişiler\" \"{Mehmet}\"", "tap \"{Mehmet}\"", "done \"Mehmet açık.\""]),
        ("Elif'e Mesajlar'dan yoldayım yaz", &["find \"Mesajlar\" \"{Elif}\"", "tap \"{Elif}\"", "type \"iMessage\" \"yoldayım\"", "tap \"Gönder\"", "expect \"yoldayım\"", "done \"Yazdım.\""]),
    ];
    let mut wrong = Vec::new();
    for (said, way) in &cases {
        let way = known_part(way);
        let learned = learn(&Thinker::plan(MODEL), &Finished { said, way: &way, result: "Tamam.", page: "app \"X\"\n1 title \"X\"", names: &[], facts: &[] }).await.expect("the teacher answers");
        let is_right = learned.as_ref().is_ok_and(|(pattern, lines)| pattern.contains('*') && lines.iter().filter(|line| line.contains("{*")).count() == 2 && !lines.iter().any(|line| line.contains("Ali") || line.contains("Yanne")));
        println!("{} {said} -> {learned:?}", if is_right { "ok   " } else { "WRONG" });
        if !is_right {
            wrong.push(said);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The same on an English phone, and whether what was learned is known again with another name in it.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn in_english_habits_are_what_a_person_would_learn() {
    struct Taught {
        case: Case,
        /// Another sentence, and the first line it has to lead to; none where somebody has to think.
        again: &'static [(&'static str, Option<&'static str>)],
    }
    const TAUGHT: [Taught; 10] = [
        Taught { case: Case { said: "show Helsinki Cathedral in Maps", way: &["find \"Maps\" \"Helsinki Cathedral\"", "done \"Helsinki Cathedral is on the map.\""], result: "Helsinki Cathedral is on the map.", pattern: Some("show * in Maps") }, again: &[("show Galata Tower in Maps", Some("find \"Maps\" \"Galata Tower\"")), ("show me how to get there in Maps", None)] },
        Taught { case: Case { said: "open the Duolingo page in the App Store", way: &["find \"App Store\" \"Duolingo\"", "tap \"Duolingo\"", "done \"The Duolingo page is open.\""], result: "The Duolingo page is open.", pattern: Some("open the * page in the App Store") }, again: &[("open the Spotify page in the App Store", Some("find \"App Store\" \"Spotify\"")), ("open the Spotify page in the App Store and install it", None)] },
        Taught { case: Case { said: "search for Miles Davis on YouTube", way: &["find \"YouTube\" \"Miles Davis\"", "done \"Here are videos of Miles Davis.\""], result: "Here are videos of Miles Davis.", pattern: Some("search for * on YouTube") }, again: &[("search for lo-fi beats on YouTube", Some("find \"YouTube\" \"lo-fi beats\"")), ("search for it on YouTube", None)] },
        Taught { case: Case { said: "send Tom a WhatsApp message saying running late", way: &["find \"WhatsApp\" \"Tom\"", "tap \"Tom\"", "type \"Message\" \"running late\"", "tap \"Send\"", "expect \"running late\"", "done \"I wrote to Tom.\""], result: "I wrote to Tom.", pattern: Some("send * a WhatsApp message saying *") }, again: &[("send Anna a WhatsApp message saying on my way", Some("find \"WhatsApp\" \"Anna\"")), ("send Anna a WhatsApp message saying that I am on my way", None)] },
        Taught { case: Case { said: "turn on dark mode", way: &["open \"Settings\" at \"prefs:root=DISPLAY\"", "tap \"Dark\"", "done \"Dark mode is on.\""], result: "Dark mode is on.", pattern: Some("turn on dark mode") }, again: &[("turn on dark mode please", Some("open \"Settings\" at \"prefs:root=DISPLAY\"")), ("turn off dark mode", None)] },
        Taught { case: Case { said: "play Sezen Aksu on Spotify", way: &["find \"Spotify\" \"Sezen Aksu\"", "tap \"Play\"", "done \"Playing Sezen Aksu.\""], result: "Playing Sezen Aksu.", pattern: Some("play * on Spotify") }, again: &[("play Miles Davis on Spotify", Some("find \"Spotify\" \"Miles Davis\"")), ("play something nice on Spotify", None)] },
        Taught { case: Case { said: "read my last message", way: &["open \"Messages\"", "look", "answer \"Your mom: come for dinner tonight.\""], result: "Your mom: come for dinner tonight.", pattern: Some("read my last message") }, again: &[("read my last message", Some("open \"Messages\"")), ("read my last email", None)] },
        Taught { case: Case { said: "now close it", way: &["tap \"Dark\"", "done \"It is off.\""], result: "It is off.", pattern: None }, again: &[] },
        Taught { case: Case { said: "show it on the map", way: &["open \"Maps\" at \"maps://?q=Yliopiston Apteekki, Mannerheimintie\"", "done \"Yliopiston Apteekki is on the map.\""], result: "Yliopiston Apteekki is on the map.", pattern: None }, again: &[] },
        Taught { case: Case { said: "directions to the second one", way: &["open \"Maps\" at \"maps://?daddr=Apteekki CityCenter\"", "done \"The way there is open.\""], result: "The way there is open.", pattern: None }, again: &[] },
    ];
    let mut wrong = Vec::new();
    for part in TAUGHT.chunks(5) {
        let ask = |taught: &'static Taught| freefall::language::Language::English.during(async move {
            let way = known_part(taught.case.way);
            (taught, learn(&Thinker::plan(MODEL), &Finished { said: taught.case.said, way: &way, result: taught.case.result, page: "app \"X\"\n1 title \"X\"", names: &[], facts: &[] }).await)
        });
        for (taught, learned) in futures_util::future::join_all(part.iter().map(ask)).await {
            let learned = learned.expect("the teacher answers");
            println!("{} {} -> {learned:?}", if learned.as_ref().map(|(pattern, _)| pattern.as_str()).ok() == taught.case.pattern { "ok   " } else { "WRONG" }, taught.case.said);
            if learned.as_ref().map(|(pattern, _)| pattern.as_str()).ok() != taught.case.pattern {
                wrong.push(taught.case.said.to_owned());
            }
            let Ok((pattern, lines)) = learned else { continue };
            freefall::language::Language::English.within(|| {
                let habit = Habit::new(&pattern, lines, jiff::civil::DateTime::default());
                for (said, expected) in taught.again {
                    let first = habit::recall(std::slice::from_ref(&habit), said, &[]).map(|(_, lines)| lines[0].clone());
                    if first.as_deref() != *expected {
                        println!("      WRONG again: {said} -> {first:?} instead of {expected:?}");
                        wrong.push((*said).to_owned());
                    }
                }
            });
        }
    }
    println!("{} of {} right", TAUGHT.len() + 14 - wrong.len(), TAUGHT.len() + 14);
    assert!(wrong.len() <= 1, "{wrong:?}");
}
