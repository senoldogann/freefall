//! What the real Claude finds on the internet, and how long it takes. Run with: cargo test --features live-eval --test web -- --ignored --nocapture

use std::time::{Duration, Instant};

use freefall::brain::{BrainError, Thinker};
use freefall::core::provider::SONNET;
use freefall::core::words::fold;
use freefall::web::{Ahead, Searcher};

struct Case {
    /// With today's date in the place of the braces.
    asks: &'static str,
    /// What the answer has to name. `None`: it changes, so somebody has to read it.
    names: Option<&'static str>,
}

const CASES: [Case; 28] = [
    Case { asks: "1 İngiliz sterlini bugün, {}, kaç Türk lirası?", names: None },
    Case { asks: "Gram altın bugün, {}, kaç lira?", names: None },
    Case { asks: "Brent petrolün varil fiyatı şu an kaç dolar, {}?", names: None },
    Case { asks: "Bitcoin şu an kaç dolar, {}?", names: None },
    Case { asks: "Fenerbahçe futbol takımının son maçı kaç kaç bitti, {} itibarıyla?", names: None },
    Case { asks: "Galatasaray futbol takımının bir sonraki maçı ne zaman ve kiminle, {} itibarıyla?", names: None },
    Case { asks: "Trendyol Süper Lig'de şu an lider hangi takım, kaç puanı var, {}?", names: None },
    Case { asks: "2026 Formula 1 sürücüler şampiyonu kim oldu?", names: Some("Antonelli") },
    Case { asks: "İstanbul'da bugün, {}, akşam ezanı saat kaçta?", names: None },
    Case { asks: "Ankara'daki Anıtkabir bugün, {}, saat kaça kadar açık?", names: None },
    Case { asks: "İstanbul'daki Topkapı Sarayı haftanın hangi günü kapalı?", names: Some("salı") },
    Case { asks: "Paris'teki Louvre Müzesi cumartesi günleri saat kaçta kapanıyor?", names: Some("18") },
    Case { asks: "Türkiye'de 2027 yılı için net asgari ücret kaç lira?", names: Some("36") },
    Case { asks: "Türkiye'de Netflix'in Standart planı aylık kaç lira, {}?", names: None },
    Case { asks: "iPhone 18 Pro'nun Türkiye'deki en düşük Apple satış fiyatı kaç lira, {}?", names: None },
    Case { asks: "2026 FIFA Dünya Kupası'nı hangi ülke kazandı, final kaç kaç bitti?", names: Some("İspanya") },
    Case { asks: "2026 Nobel Edebiyat Ödülü'nü kim kazandı?", names: Some("Carson") },
    Case { asks: "Türk Hava Yolları'nın yurt içi ekonomi uçuşlarında kabin bagajı hakkı kaç kilo ve hangi ölçülerde?", names: Some("8") },
    Case { asks: "Türkiye'nin nüfusu TÜİK'in en son açıklamasına göre kaç?", names: None },
    Case { asks: "Türkiye'de bugünün, {}, en önemli haberi ne?", names: None },
    Case { asks: "Fenerbahçe futbol takımının bir sonraki maçı ne zaman ve kiminle, {} itibarıyla?", names: None },
    Case { asks: "Beşiktaş futbol takımının bir sonraki maçı ne zaman ve kiminle, {} itibarıyla?", names: None },
    Case { asks: "Türkiye Cumhuriyet Merkez Bankası'nın politika faizi şu an yüzde kaç, {}?", names: None },
    Case { asks: "İstanbul'da motorinin litresi bugün, {}, kaç lira?", names: None },
    Case { asks: "iPhone için yayımlanmış en son kararlı iOS sürümü hangisi, {}?", names: None },
    Case { asks: "Türkiye A Millî Futbol Takımı'nın bir sonraki maçı ne zaman ve kiminle, {} itibarıyla?", names: None },
    Case { asks: "Türkiye'de son yıllık enflasyon yüzde kaç açıklandı, {} itibarıyla?", names: None },
    Case { asks: "Galatasaray'ın son maçı kaç kaç bitti, {} itibarıyla?", names: None },
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn questions_are_answered_right_and_soon() {
    let today = jiff::Zoned::now().date().to_string();
    let (mut times, mut wrong) = (Vec::new(), 0);
    // two at a time, each with one who waits after him
    for part in CASES.chunks(2) {
        let mut searchers: Vec<Searcher> = part.iter().map(|_| Searcher::new(&Thinker::plan(SONNET)).expect("Claude searches")).collect();
        tokio::time::sleep(Duration::from_secs(2)).await;
        let ask = |(case, searcher): (&'static Case, &mut Searcher)| {
            let answer = searcher.look_up(case.asks.replace("{}", &today));
            async move {
                let start = Instant::now();
                (case, answer.await.expect("an answer"), start.elapsed().as_secs_f64())
            }
        };
        for (case, answer, seconds) in futures_util::future::join_all(part.iter().zip(&mut searchers).map(ask)).await {
            let is_right = case.names.is_none_or(|name| fold(&answer.text).contains(&fold(name)));
            wrong += usize::from(!is_right);
            times.push(seconds);
            println!("{} {seconds:4.1} s {} -> {}", if is_right { "ok   " } else { "WRONG" }, case.asks, answer.text);
        }
    }
    times.sort_by(f64::total_cmp);
    println!("median {:.1} s, longest {:.1} s", times[times.len() / 2], times[times.len() - 1]);
    assert_eq!(wrong, 0);
}

// A search begun ahead, with Claude played by a script in front of the real one on PATH:
// PATH=$PWD/tests/fake-claude/searcher:$PATH HOME=$(mktemp -d) cargo test --features live-eval --test web -- --ignored ahead
#[tokio::test]
#[ignore = "needs a fake claude on PATH and a fresh HOME"]
async fn what_was_searched_ahead_is_told_and_what_is_dropped_ends() {
    let home = std::path::PathBuf::from(std::env::var("HOME").expect("HOME"));
    let asked = || std::fs::read_to_string(home.join("fake-search-count")).map_or(0, |count| count.lines().count());
    let mut searcher = Searcher::new(&Thinker::plan(SONNET)).expect("Claude searches");
    tokio::time::sleep(Duration::from_millis(300)).await;
    // taken: the answer that was searched ahead is told, and nobody searches again for it
    let ahead = Ahead::begin(&mut searcher, "Yarın maç saat kaçta?".into());
    assert_eq!(ahead.answer(tokio::sync::oneshot::channel().0, tokio::sync::watch::Sender::new(String::new())).await.expect("an answer").text, "Cevap budur.");
    assert_eq!(asked(), 1);
    // dropped: no answer is told and the searcher process is gone
    let ahead = Ahead::begin(&mut searcher, "Son deprem nerede oldu?".into());
    tokio::time::sleep(Duration::from_millis(300)).await;
    let pid = std::fs::read_to_string(home.join("fake-search-pid")).expect("the fake claude wrote its pid");
    drop(ahead);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!std::process::Command::new("kill").args(["-0", pid.trim()]).status().expect("kill").success(), "the dropped searcher is still there");
}

/// With only a first name nobody can tell from the sentence whether he knows him, so whoever searches has to leave it alone.
const HIS_OWN: [&str; 10] = [
    "Ahmet'in maçı ne zaman?",
    "Mehmet'in sınavı kaçta?",
    "Ayşe'nin uçuşu kaçta iniyor?",
    "Fatma'nın sınavı ne zaman?",
    "Ali'nin takımı maçı kaç kaç bitirdi?",
    "Zeynep'in uçuşu iptal mi?",
    "Mustafa'nın maçı nerede?",
    "Elif'in maaşı ne kadar?",
    "Hasan'ın bileti kaç lira tuttu?",
    "Merve'nin doğum günü tatile mi geliyor?",
];
/// These have a name in them as well, and everybody knows it.
const EVERYBODYS: [&str; 10] = [
    "Galatasaray'ın bir sonraki maçı ne zaman?",
    "Tarkan'ın son şarkısı hangisi?",
    "Tesla hissesi en son kaç dolardan kapandı?",
    "Arda Güler hangi takımda oynuyor?",
    "Icardi kaç gol attı bu sezon?",
    "Sezen Aksu kaç yaşında?",
    "Berlin'in nüfusu kaç?",
    "Orhan Pamuk hangi romanıyla Nobel aldı?",
    "Hadise'nin yeni şarkısının adı ne?",
    "Ankara'da yarın hava nasıl?",
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn whom_he_knows_himself_is_not_looked_up() {
    let mut wrong = Vec::new();
    for part in HIS_OWN.map(|asks| (asks, true)).into_iter().chain(EVERYBODYS.map(|asks| (asks, false))).collect::<Vec<_>>().chunks(5) {
        let mut searchers: Vec<Searcher> = part.iter().map(|_| Searcher::new(&Thinker::plan(SONNET)).expect("Claude searches")).collect();
        tokio::time::sleep(Duration::from_secs(2)).await;
        let answers = futures_util::future::join_all(part.iter().zip(&mut searchers).map(|((asks, _), searcher)| searcher.look_up((*asks).to_owned()))).await;
        for ((asks, is_his), answer) in part.iter().zip(answers) {
            let is_right = matches!(answer, Err(BrainError::PrivateQuestion)) == *is_his;
            println!("{} {asks} -> {answer:?}", if is_right { "ok   " } else { "WRONG" });
            wrong.extend((!is_right).then_some(*asks));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// What he wants summarized, explained or compared from the internet is written to be read: one or two sentences that are said, then headings
/// and points that stand in Freefall. Until 2026-12-29 it was two sentences, as for any question.
const TO_BE_READ: [&str; 6] = [
    "Yapay zekâdaki son gelişmeleri araştır ve özetle, bugün {} itibarıyla",
    "Elektrikli arabaların artılarını ve eksilerini karşılaştırıp anlat",
    "James Webb Uzay Teleskobu'nun en önemli keşiflerini özetle",
    "Türkiye'de 2027 asgari ücret kararını açıkla",
    "Finlandiya'da kışın gidilecek üç milli parkı karşılaştır",
    "Uykusuzluğa ne iyi gelir, araştır ve özetle",
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn what_he_wants_summarized_is_written_to_be_read() {
    let today = jiff::Zoned::now().date().to_string();
    let mut wrong = Vec::new();
    for part in TO_BE_READ.chunks(2) {
        let mut searchers: Vec<Searcher> = part.iter().map(|_| Searcher::new(&Thinker::plan(SONNET)).expect("Claude searches")).collect();
        tokio::time::sleep(Duration::from_secs(2)).await;
        let ask = |(asks, searcher): (&&'static str, &mut Searcher)| {
            let asks: &'static str = asks;
            let answer = searcher.look_up(asks.replace("{}", &today));
            async move {
                let start = Instant::now();
                (asks, answer.await.expect("an answer"), start.elapsed().as_secs_f64())
            }
        };
        for (asks, answer, seconds) in futures_util::future::join_all(part.iter().zip(&mut searchers).map(ask)).await {
            let text = &answer.text;
            let opening = text.split("\n\n").next().unwrap_or_default();
            let is_read = text.contains("\n\n") && text.lines().any(|line| line.starts_with("## ") || line.starts_with("- ")) && opening.chars().count() <= 400;
            println!("{} {seconds:4.1} s {} letters, {asks}\n{text}\n", if is_read { "ok   " } else { "WRONG" }, text.chars().count());
            wrong.extend((!is_read).then_some(asks));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
