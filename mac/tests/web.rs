//! What the real Claude finds on the internet, and how long it takes. Run with: cargo test --features live-eval --test web -- --ignored --nocapture

use std::time::{Duration, Instant};

use freefall::brain::Thinker;
use freefall::core::provider::SONNET;
use freefall::core::words::fold;
use freefall::web::Searcher;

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
            let is_right = case.names.is_none_or(|name| fold(&answer).contains(&fold(name)));
            wrong += usize::from(!is_right);
            times.push(seconds);
            println!("{} {seconds:4.1} s {} -> {answer}", if is_right { "ok   " } else { "WRONG" }, case.asks);
        }
    }
    times.sort_by(f64::total_cmp);
    println!("median {:.1} s, longest {:.1} s", times[times.len() / 2], times[times.len() - 1]);
    assert_eq!(wrong, 0);
}
