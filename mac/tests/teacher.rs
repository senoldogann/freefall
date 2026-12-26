//! What the real Claude makes a habit of. Run with: cargo test --features live-eval --test teacher -- --ignored --nocapture

use freefall::brain::Thinker;
use freefall::core::fact::{self, Memory, Name, New, Source};
use freefall::teacher::{Finished, MODEL, learn};

struct Case {
    said: &'static str,
    way: &'static [&'static str],
    result: &'static str,
    /// `None`: this is nothing to make a habit of.
    pattern: Option<&'static str>,
}

const CASES: [Case; 10] = [
    Case { said: "Haritalar'da Helsinki katedralini göster", way: &["find \"Harita\" \"Helsinki katedrali\"", "done \"Helsinki Katedrali haritada açık.\""], result: "Helsinki Katedrali haritada açık.", pattern: Some("Haritalar'da *'yi göster") },
    Case { said: "App Store'da Duolingo sayfasını aç", way: &["find \"App Store\" \"Duolingo\"", "tap \"Duolingo\"", "done \"Duolingo sayfası açık.\""], result: "Duolingo sayfası açık.", pattern: Some("App Store'da * sayfasını aç") },
    Case { said: "YouTube'da Barış Manço ara", way: &["find \"YouTube\" \"Barış Manço\"", "done \"Barış Manço videoları açık.\""], result: "Barış Manço videoları açık.", pattern: Some("YouTube'da * ara") },
    Case { said: "WhatsApp'tan Ali'ye geç kalacağım yaz", way: &["find \"WhatsApp\" \"Ali\"", "tap \"Ali\"", "type \"Mesaj\" \"geç kalacağım\"", "tap \"Gönder\"", "expect \"geç kalacağım\"", "done \"Ali'ye yazdım.\""], result: "Ali'ye yazdım.", pattern: Some("WhatsApp'tan *'ye * yaz") },
    Case { said: "Karanlık modu aç", way: &["open \"Ayarlar\" at \"prefs:root=DISPLAY\"", "tap \"Koyu\"", "done \"Karanlık mod açık.\""], result: "Karanlık mod açık.", pattern: Some("Karanlık modu aç") },
    Case { said: "Instagram'da Ronaldo'yu takip et", way: &["open \"Instagram\" at \"instagram://user?username=cristiano\"", "tap \"Takip Et\"", "expect \"Takip\"", "done \"Cristiano Ronaldo takip edildi.\""], result: "Cristiano Ronaldo takip edildi.", pattern: None },
    Case { said: "Haritalar'da en yakın eczaneyi göster", way: &["find \"Harita\" \"eczane\"", "look", "tap \"Kastellin apteekki, Eczane · 2,6 km\" (chosen after looking at the page)", "done \"En yakın eczane açık.\""], result: "En yakın eczane açık.", pattern: Some("Haritalar'da en yakın *'yi göster") },
    Case { said: "Şimdi onu kapat", way: &["tap \"Koyu\"", "done \"Kapattım.\""], result: "Kapattım.", pattern: None },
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
            let way: Vec<String> = case.way.iter().map(|line| (*line).to_owned()).collect();
            (case, learn(&Thinker::plan(MODEL), &Finished { said: case.said, way: &way, result: case.result, page: "app \"X\"\n1 title \"X\"", names: &[], facts: &[] }).await)
        };
        for (case, learned) in futures_util::future::join_all(part.iter().map(ask)).await {
            let learned = learned.expect("the teacher answers");
            let is_right = learned.as_ref().map(|(pattern, _)| pattern.as_str()) == case.pattern;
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
        let way: Vec<String> = way.iter().map(|line| (*line).to_owned()).collect();
        let learned = learn(&Thinker::plan(MODEL), &Finished { said, way: &way, result: "Tamam.", page: "app \"X\"\n1 title \"X\"", names: &names, facts: &[] }).await.expect("the teacher answers");
        let is_right = learned.as_ref().is_some_and(|(learned, _)| learned == pattern);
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
    let new = |text: &str, name: Option<Name>| New { text: text.into(), slot: None, name, quote: String::new(), source: Source::Said, until: None, is_on_purpose: true };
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
        let way: Vec<String> = way.iter().map(|line| (*line).to_owned()).collect();
        let facts: Vec<_> = fact::about(&memory.facts, said, today).into_iter().cloned().collect();
        let learned = learn(&Thinker::plan(MODEL), &Finished { said, way: &way, result: "Tamam.", page: "app \"X\"\n1 title \"X\"", names: &names, facts: &facts }).await.expect("the teacher answers");
        let is_right = learned.as_ref().is_some_and(|(pattern, _)| wanted.iter().all(|word| pattern.contains(word)));
        right += usize::from(is_right);
        println!("{} {said} -> {learned:?}", if is_right { "ok   " } else { "WRONG" });
    }
    println!("{right} of {} right", cases.len());
    assert!(right >= cases.len() - 1);
}

/// He seldom says a thing twice in the same words. What he may say instead was written down before anybody asked the model.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_request_is_known_in_other_words() {
    use freefall::core::habit;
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
