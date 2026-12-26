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
