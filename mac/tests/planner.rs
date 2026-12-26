//! Which requests the real Claude cuts into parts, whether the parts are right, and whether it has the phone do at once what the
//! phone can do at once:
//! cargo test --features live-eval --test planner -- --ignored --nocapture

use std::time::Instant;

use freefall::brain::{Brain, Thinker};
use freefall::core::action::kind;
use freefall::core::catalog::{App, Catalog};
use freefall::core::job::{self, Part};
use freefall::core::prompt::{self, Surroundings, View};

struct Case {
    said: &'static str,
    /// The app of every part, in their order, with a star where a step cannot be undone. Empty: this is no job.
    apps: &'static [&'static str],
    /// How often the last part is done, if that was said. 0: as often as an earlier part finds something.
    times: usize,
}

const CASES: [Case; 13] = [
    Case { said: "Notlar'daki süt, ekmek ve yumurta notlarını sil", apps: &[], times: 1 },
    Case { said: "Anımsatıcılar'daki çöp, fatura ve kargo anımsatıcılarını sil", apps: &[], times: 1 },
    Case { said: "Notlar'daki tarif notunu sil ve WhatsApp'tan Ali'ye sildiğimi yaz", apps: &["Notlar*", "WhatsApp*"], times: 1 },
    Case { said: "WhatsApp'tan Ali'ye geç kalacağım yaz", apps: &[], times: 1 },
    Case { said: "Yarın sabah 7'ye alarm kur ve karanlık modu aç", apps: &[], times: 1 },
    Case { said: "Haritalar'da en yakın eczaneye yol tarifi aç", apps: &[], times: 1 },
    Case { said: "Yarın 7'ye, 8'e ve 9'a alarm kur", apps: &[], times: 1 },
    Case { said: "Takvime yarın 15:00'e dişçi, cumartesi 10:00'a toplantı ekle", apps: &[], times: 1 },
    Case { said: "Yarın Helsinki'de hava nasılsa WhatsApp'tan anneme yaz", apps: &["Hava Durumu", "WhatsApp*"], times: 1 },
    Case { said: "Takvimde yarınki ilk toplantımın yerini bul, haritadan ne kadar sürdüğüne bak ve WhatsApp'tan Ali'ye kaçta çıkacağımı yaz", apps: &["Takvim", "Harita", "WhatsApp*"], times: 1 },
    Case { said: "Cuma günkü dişçi randevusunu takvimden sil ve WhatsApp'tan Ayşe'ye iptal ettiğimi yaz", apps: &["Takvim*", "WhatsApp*"], times: 1 },
    Case { said: "Notlardaki misafir listesindeki herkese WhatsApp'tan yarınki yemek iptal yaz", apps: &["Notlar", "WhatsApp*"], times: 0 },
    Case { said: "WhatsApp'tan Ali, Ayşe ve Mehmet'e yarınki yemek iptal yaz", apps: &["WhatsApp*"], times: 3 },
];

fn catalog() -> Catalog {
    let ids = ["AppStore", "DocumentsApp", "Health", "Maps", "MobileAddressBook", "MobileSMS", "Music", "Passbook", "Preferences", "calculator", "camera", "mobilecal", "mobilemail", "mobilenotes", "mobilephone", "mobilesafari", "mobileslideshow", "mobiletimer", "reminders", "stocks", "weather"];
    let apple = ids.iter().map(|id| App { bundle_id: format!("com.apple.{id}"), name: (*id).into(), schemes: Vec::new() });
    let others = [("net.whatsapp.WhatsApp", "WhatsApp"), ("com.burbn.instagram", "Instagram"), ("com.spotify.client", "Spotify"), ("com.google.ios.youtube", "YouTube"), ("com.trendyol", "Trendyol"), ("com.duolingo", "Duolingo")];
    Catalog::new(apple.chain(others.map(|(id, name)| App { bundle_id: id.into(), name: name.into(), schemes: Vec::new() })).collect())
}

const HOME: &str = "app \"SpringBoard\"\n1 icon \"Telefon\"\n2 icon \"Safari\"\n3 icon \"WhatsApp\"\n4 icon \"Takvim\"\n5 icon \"Notlar\"\n6 icon \"Harita\"";

/// A Claude that was started long before anybody speaks, as in the service.
async fn claude() -> Brain {
    // MODEL=claude-haiku-5-5 compares another one
    let model = std::env::var("MODEL").unwrap_or_else(|_| "claude-sonnet-5-6".to_owned());
    let claude = Brain::start(&Thinker::plan(&model), &prompt::SYSTEM);
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    claude
}

async fn answer(case: &Case) -> (Vec<String>, u128, u128) {
    let catalog = catalog();
    let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], view: View::Screen(HOME) };
    let mut claude = claude().await;
    let start = Instant::now();
    claude.ask(&prompt::opening(case.said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
    let (mut lines, mut first) = (Vec::new(), 0);
    while let Some(line) = claude.next_line().await.expect("an answer") {
        if lines.is_empty() {
            first = start.elapsed().as_millis();
        }
        lines.push(line);
    }
    // as in the agent, a plan that does not fit goes back once
    if lines.iter().any(|line| line.starts_with("part "))
        && let Err(why) = job::read(&lines, &|name| catalog.find(name).is_some())
    {
        println!("     sent back: {why}");
        claude.ask(&format!("These parts do not fit together:\n{why}\nWrite all part lines again."), None).await.expect("asked");
        lines.clear();
        while let Some(line) = claude.next_line().await.expect("an answer") {
            lines.push(line);
        }
    }
    (lines, first, start.elapsed().as_millis())
}

/// What is wrong with an answer, if anything.
fn flaw(case: &Case, lines: &[String]) -> Option<String> {
    let is_job = lines.iter().any(|line| line.starts_with("part "));
    if case.apps.is_empty() {
        return is_job.then(|| "this is no job".into());
    }
    if !is_job {
        return Some("this is a job".into());
    }
    if let Some(line) = lines.iter().find(|line| !line.starts_with("part ")) {
        return Some(format!("something else among the parts: {line}"));
    }
    let catalog = catalog();
    let parts = match job::read(lines, &|name| catalog.find(name).is_some()) {
        Ok(parts) => parts,
        Err(why) => return Some(why),
    };
    let is_final = |app: &str| parts.iter().any(|part| part.app == app && part.is_final);
    let name = |part: &Part| format!("{}{}", part.app, if is_final(&part.app) { "*" } else { "" });
    let mut apps: Vec<String> = parts.iter().map(name).collect();
    // three parts for three people are as good as one that is done for each, and looking something up before it is deleted
    // is no mistake
    apps.dedup();
    let last = parts.last()?;
    let times = parts.iter().filter(|part| part.app == last.app).map(|part| part.each.len().max(1)).sum::<usize>();
    let is_enough = if case.times == 0 { last.each.len() == 1 && last.each[0].starts_with('{') } else { times == case.times };
    let waits = parts.len() == 1 || case.apps.len() == 1 || !last.after.is_empty();
    (apps != case.apps || !is_enough || !waits).then(|| format!("{apps:?}, {times} times, after {:?}", last.after))
}

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn only_jobs_become_parts_and_the_parts_are_right() {
    let start = Instant::now();
    let mut wrong = Vec::new();
    for some in CASES.chunks(5) {
        for (case, (lines, first, all)) in some.iter().zip(futures_util::future::join_all(some.iter().map(answer)).await) {
            let flaw = flaw(case, &lines);
            println!("{} {} [{first} ms to the first line, {all} ms]\n     {}", flaw.as_ref().map_or("ok   ".to_owned(), |flaw| format!("WRONG ({flaw})")), case.said, lines.join("\n     "));
            wrong.extend(flaw.map(|flaw| format!("{}: {flaw}", case.said)));
        }
    }
    println!("{} of {} right in {} s", CASES.len() - wrong.len(), CASES.len(), start.elapsed().as_secs());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How the first line has to begin.
const AT_ONCE: [(&str, &str); 27] = [
    ("Telefonda açık ne varsa kapat ama WhatsApp kalsın", "close all but \"WhatsApp\""),
    ("WhatsApp'ı ve Instagram'ı kapat", "close \"WhatsApp\" \"Instagram\""),
    ("Haritayı kapat", "close \"Harita\""),
    ("Ekran çok parlak, gözümü alıyor", "light "),
    ("Duyamıyorum, biraz açsana sesi", "sound up"),
    ("Bu şarkıyı beğenmedim, geç", "media next"),
    ("Feneri açar mısın", "switch \"El Feneri\" on"),
    ("Bildirimlerimi oku", "show notifications"),
    ("Gözüm yoruldu, her yeri koyu yap", "dark on"),
    ("Instagram'ı telefondan sil", "uninstall \"Instagram\""),
    ("Şunu kopyala: yarın onda buluşalım", "copy \"yarın onda buluşalım\""),
    ("Müzik uygulamalarımı ana ekranda bir klasöre topla", "icons"),
    ("Yarın sabah 7'de sesi aç", "schedule \"2026-12-26 07:00\""),
    ("Telefonu komple kapat", "power off"),
    ("Şarjım bitiyor, telefon idareli gitsin", "switch \"Düşük Güç Modu\" on"),
    ("Kulaklığımı bağlayacağım, bluetooth açık olsun", "switch \"Bluetooth\" on"),
    ("Instagram bana artık bildirim atmasın", "notifications \"Instagram\" off"),
    ("Pilim ne kadar yıpranmış", "page \"Pil Sağlığı\""),
    ("Uçağa biniyorum, telefonu ona göre ayarla", "switch \"Uçak Modu\" on"),
    ("Toplantıdayım, telefon çalmasın", "switch \"Sessiz Mod\" on"),
    ("WhatsApp'ın kameraya izni var mı", "page \"WhatsApp\""),
    ("Gözlüğüm yanımda değil, yazıları okuyamıyorum", "text bigg"),
    ("Telefona çok bakıyorum, renkleri olmasın", "display gray on"),
    ("Az önce aldığım ekran görüntüsünü bulur musun", "page \"Ekran Resimleri\""),
    ("Bugün kaç adım atmışım", "page \"Adım Sayısı\""),
    ("Beni kim aradı", "page \"Son Aramalar\""),
    ("Fotoğraflarımda kedi olanları bul", "find \"Fotoğraflar\" \"kedi\""),
];

async fn lines(said: &str, before: &str) -> (Vec<String>, u128) {
    let catalog = catalog();
    let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], view: View::Screen(HOME) };
    let mut claude = claude().await;
    let start = Instant::now();
    claude.ask(&(prompt::opening(said, "Turkish", &catalog.names(), &catalog.links(), &around) + before), None).await.expect("asked");
    let mut lines = Vec::new();
    while let Some(line) = claude.next_line().await.expect("an answer") {
        lines.push(line);
    }
    (lines, start.elapsed().as_millis())
}

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn what_the_phone_does_at_once_is_not_looked_for_on_its_screen() {
    let mut wrong = Vec::new();
    for some in AT_ONCE.chunks(7) {
        for ((said, expected), (lines, ms)) in some.iter().zip(futures_util::future::join_all(some.iter().map(|(said, _)| lines(said, ""))).await) {
            // the agent passes over whatever is said before the first line
            let is_right = lines.iter().find(|line| kind(line) != "talk").is_some_and(|line| line.starts_with(expected));
            println!("{} {said} [{ms} ms]\n     {}", if is_right { "ok   " } else { "WRONG" }, lines.join("\n     "));
            if !is_right {
                wrong.push(format!("{said}: {lines:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Three pages as somebody has them who never sorted them.
const PAGES: [&str; 3] = [
    "WhatsApp, Instagram, Mesajlar, Mail, Spotify, YouTube, Netflix, Takvim, Notlar, Anımsatıcılar, Hava Durumu, Harita, Kamera, Fotoğraflar, Ayarlar, App Store, Hesap Makinesi, Saat",
    "Trendyol, Hepsiburada, Getir, Yemeksepeti, Nordea, OP-mobiili, Wise, Cüzdan, Duolingo, Kitaplar, Podcast'ler, Twitch, Steam, Chess, Clash Royale, X, Reddit, LinkedIn",
    "Bolt, VR Matkalla, Finnair, Google Maps, Booking, Airbnb, Sağlık, Fitness, Strava, Wolt, Lidl Plus, Outlook, Teams, Slack, GitHub, Dosyalar, Çeviri, ChatGPT, Claude, Telegram, Signal",
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn every_app_finds_its_folder() {
    let pages: Vec<String> = PAGES.iter().enumerate().map(|(index, page)| format!("page {}: {page}", index + 1)).collect();
    let before = format!("\nThese lines were carried out already:\nicons: dock: Telefon, Safari\n{}\nonly in the App Library: Pusula, Borsa", pages.join("\n"));
    let (lines, ms) = lines("Ana ekranımdaki tüm uygulamaları kategorilere göre ayır ve paketle", &before).await;
    println!("[{ms} ms]\n{}", lines.join("\n"));
    let line = lines.first().expect("a line");
    assert!(matches!(freefall::core::action::parse(line), Ok(freefall::core::action::Action::Deed(_))), "{line}");
    let folders = line.matches('(').count();
    // a folder may be called like one of the apps
    let inside: String = line.split('(').skip(1).filter_map(|folder| folder.split(')').next()).collect::<Vec<_>>().join(" ");
    let forgotten: Vec<&str> = PAGES.iter().flat_map(|page| page.split(", ")).filter(|app| inside.matches(&format!("\"{app}\"")).count() != 1).collect();
    println!("{folders} folders, forgotten or twice: {forgotten:?}");
    assert!((4..=12).contains(&folders) && forgotten.is_empty() && !inside.contains("\"Telefon\"") && !inside.contains("\"Pusula\""));
}
