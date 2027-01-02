//! Which requests the real Claude cuts into parts, whether the parts are right, and whether it has the phone do at once what the
//! phone can do at once:
//! cargo test --features live-eval --test planner -- --ignored --nocapture

use std::time::Instant;

use freefall::brain::{Brain, Thinker};
use freefall::core::action::{self, Action, Aim, kind};
use freefall::core::atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::job::{self, Part};
use freefall::core::prompt::{self, Surroundings, View};
use freefall::core::schedule;
use freefall::core::words::fold;
use freefall::language::Language;
use futures_util::StreamExt;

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
    // one message, whatever it needs of other apps: cut into parts such a request took twice as long and was more often wrong (2026-12-30)
    Case { said: "Yarın Helsinki'de hava nasılsa WhatsApp'tan anneme yaz", apps: &[], times: 1 },
    Case { said: "Takvimde yarınki ilk toplantımın yerini bul, haritadan ne kadar sürdüğüne bak ve WhatsApp'tan Ali'ye kaçta çıkacağımı yaz", apps: &[], times: 1 },
    Case { said: "Cuma günkü dişçi randevusunu takvimden sil ve WhatsApp'tan Ayşe'ye iptal ettiğimi yaz", apps: &["Takvim*", "WhatsApp*"], times: 1 },
    Case { said: "Notlardaki misafir listesindeki herkese WhatsApp'tan yarınki yemek iptal yaz", apps: &["Notlar", "WhatsApp*"], times: 0 },
    Case { said: "WhatsApp'tan Ali, Ayşe ve Mehmet'e yarınki yemek iptal yaz", apps: &["WhatsApp*"], times: 3 },
];

fn apps() -> Vec<App> {
    let ids = ["AppStore", "DocumentsApp", "Health", "Maps", "MobileAddressBook", "MobileSMS", "Music", "Passbook", "Preferences", "calculator", "camera", "mobilecal", "mobilemail", "mobilenotes", "mobilephone", "mobilesafari", "mobileslideshow", "mobiletimer", "reminders", "stocks", "weather"];
    let apple = ids.iter().map(|id| App { bundle_id: format!("com.apple.{id}"), name: (*id).into(), schemes: Vec::new() });
    let others = [("net.whatsapp.WhatsApp", "WhatsApp"), ("com.burbn.instagram", "Instagram"), ("com.spotify.client", "Spotify"), ("com.google.ios.youtube", "YouTube"), ("com.trendyol", "Trendyol"), ("com.duolingo", "Duolingo")];
    apple.chain(others.map(|(id, name)| App { bundle_id: id.into(), name: name.into(), schemes: Vec::new() })).collect()
}

fn catalog() -> Catalog {
    Catalog::new(apps())
}

/// The same with whatever the requests of others speak of.
fn full_catalog() -> Catalog {
    let more = ["Slack", "Signal", "Telegram", "Discord", "Teams", "LinkedIn", "FaceTime", "Bul", "Netflix", "Uber", "Audible", "Google Maps"];
    let more = more.iter().map(|name| App { bundle_id: format!("app.{}", name.replace(' ', "")), name: (*name).into(), schemes: Vec::new() });
    Catalog::new(apps().into_iter().chain(more).collect())
}

const HOME: &str = "app \"SpringBoard\"\n1 icon \"Telefon\"\n2 icon \"Safari\"\n3 icon \"WhatsApp\"\n4 icon \"Takvim\"\n5 icon \"Notlar\"\n6 icon \"Harita\"";

/// A Claude that was started long before anybody speaks, as in the service.
async fn claude() -> Brain {
    // MODEL=claude-haiku-5-5 compares another one
    let model = std::env::var("MODEL").unwrap_or_else(|_| freefall::core::provider::SONNET.to_owned());
    let claude = Brain::start(&Thinker::plan(&model), &prompt::SYSTEM);
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    claude
}

async fn answer(said: &str) -> (Vec<String>, u128, u128) {
    answer_on(said, &catalog()).await
}

async fn answer_on(said: &str, catalog: &Catalog) -> (Vec<String>, u128, u128) {
    let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: "", maps: "", view: View::Screen(HOME) };
    let mut claude = claude().await;
    let start = Instant::now();
    claude.ask(&prompt::opening(said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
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
        for (case, (lines, first, all)) in some.iter().zip(futures_util::future::join_all(some.iter().map(|case| answer(case.said))).await) {
            let flaw = flaw(case, &lines);
            println!("{} {} [{first} ms to the first line, {all} ms]\n     {}", flaw.as_ref().map_or("ok   ".to_owned(), |flaw| format!("WRONG ({flaw})")), case.said, lines.join("\n     "));
            wrong.extend(flaw.map(|flaw| format!("{}: {flaw}", case.said)));
        }
    }
    println!("{} of {} right in {} s", CASES.len() - wrong.len(), CASES.len(), start.elapsed().as_secs());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How the first line has to begin.
const AT_ONCE: [(&str, &str); 30] = [
    // `weather` tells the sky, the degrees and the rain of a day, and nothing finer
    ("Helsinki'de yarın rüzgâr ne kadar sert esecek", "web "),
    ("İzmir'de yarın öğleden sonra üçte yağmur yağıyor olacak mı", "web "),
    ("Roma'da yarın hissedilen sıcaklık ve nem ne kadar", "web "),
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

/// A request in an app that nobody knows, what its map tells after it was used before, and the lines the whole way has, in this
/// order, each by how it begins and a word in it.
struct Way {
    app: &'static str,
    said: &'static str,
    map: &'static str,
    lines: &'static [(&'static str, &'static str)],
    end: End,
}

/// How the first answer has to end.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// With something that proves it, and done.
    Proved,
    /// The same, or with one look at the end, because nobody can know how the app shows it.
    ProvedOrSeen,
    /// With done, or with a look before a step of which the map says nothing.
    Open,
}

const WAYS: [Way; 6] = [
    Way {
        app: "Pano", said: "Pano'da kar yağdı diye gönderi paylaş",
        map: "tabs: \"Akış\", \"Vitrin\", \"Profil\"\nAkış: button \"Oluştur\" opens Yeni Gönderi\nYeni Gönderi: field \"Metin\"; button \"Paylaş\" once something is written opens Akış; button \"Vazgeç\"",
        lines: &[("tap", "Oluştur"), ("type", "ar yağdı"), ("tap", "Paylaş")],
        end: End::Proved,
    },
    Way {
        app: "Karalama", said: "Karalama'ya alışveriş başlığıyla süt ve ekmek yaz",
        map: "Karalama: button \"Yeni\" opens a page; search \"Ara\"; a row opens its page\nthe page \"Yeni\" on Karalama opens: field \"Başlık\"; field \"İçerik\"; button \"Kaydet\" once something is written opens Karalama",
        lines: &[("tap", "Yeni"), ("type", "lışveriş"), ("type", "ekmek"), ("tap", "Kaydet")],
        end: End::Proved,
    },
    Way {
        app: "Sofram", said: "Sofram'da mercimek çorbası tarifini bul ve favorilere ekle",
        map: "tabs: \"Keşfet\", \"Ara\", \"Listelerim\"\nAra: search \"Ara\"; a row opens its page\nthe page of a row on Ara: button \"Favorilere ekle\"; button \"Paylaş\"",
        lines: &[("", "ercimek"), ("tap", "ercimek"), ("tap", "Favorilere ekle")],
        end: End::ProvedOrSeen,
    },
    Way {
        app: "Durak", said: "Durak uygulamasında karanlık modu aç",
        map: "tabs: \"Harita\", \"Hatlar\", \"Hesabım\"\nHesabım: button \"Ayarlar\" opens Ayarlar; button \"Yardım\"\nAyarlar: switch \"Karanlık mod\"; switch \"Bildirimler\"",
        lines: &[("tap", "Hesabım"), ("tap", "Ayarlar"), ("set", "Karanlık mod")],
        // the name of a switch stands there whether it has moved or not
        end: End::ProvedOrSeen,
    },
    Way {
        app: "Mahalle", said: "Mahalle'de profilimdeki hakkında yazısını Oulu'da yaşıyorum yap",
        map: "tabs: \"Ana Sayfa\", \"İlanlar\", \"Profil\"\nProfil: button \"Düzenle\" opens Profili Düzenle; button \"Ayarlar\" opens Ayarlar\nProfili Düzenle: field \"Hakkında\"; field \"Ad\"; button \"Kaydet\" once something is written opens Profil",
        lines: &[("tap", "Profil"), ("tap", "Düzenle"), ("type", "Hakkında"), ("tap", "Kaydet")],
        end: End::Proved,
    },
    Way {
        app: "Kulüp", said: "Kulüp'te cumartesi yürüyüş adında yeni bir etkinlik oluştur",
        map: "tabs: \"Takvim\", \"Gruplar\", \"Mesajlar\"\nTakvim: button \"Etkinlik ekle\" opens Yeni Etkinlik; a row opens its page\nYeni Etkinlik: field \"Ad\"; field \"Açıklama\"; button \"Oluştur\" once something is written opens Takvim",
        lines: &[("tap", "Etkinlik ekle"), ("type", "ürüyüş"), ("tap", "Oluştur")],
        end: End::Proved,
    },
];
/// So often each of them is asked, with the map and without. The time to the first line varies by more than what is looked for.
const ROUNDS: usize = 4;

/// What is missing on a way, if anything.
fn gap(way: &Way, lines: &[String]) -> Option<String> {
    let mut rest = lines.iter();
    let missing = way.lines.iter().find(|(start, word)| !rest.any(|line| line.starts_with(start) && line.contains(word)));
    let is_stop = |line: &String| ["look", "picture", "part "].iter().any(|stop| line.starts_with(stop));
    let (after, stop) = (rest.collect::<Vec<_>>(), lines.iter().position(is_stop));
    let is_done = lines.last().is_some_and(|line| line.starts_with("done"));
    let is_proved = is_done && after.iter().any(|line| line.starts_with("expect"));
    let is_seen_at_the_end = stop.is_some_and(|at| at + 1 == lines.len());
    match (way.end, missing) {
        (End::Open, None) => (!is_done && stop.is_none()).then(|| "no end".to_owned()),
        // it looked before the step that is missing, and has not said that it was done
        (End::Open, Some(_)) if is_seen_at_the_end => None,
        (_, Some((start, word))) => Some(format!("no {start} {word}")),
        (End::ProvedOrSeen, None) if is_seen_at_the_end => None,
        (_, None) if stop.is_some() => Some("it looks".to_owned()),
        (_, None) => (!is_proved).then(|| "no proof".to_owned()),
    }
}

/// The first answer, and after how many ms its first line came.
async fn first_answer(way: &Way, has_map: bool) -> (Vec<String>, u128) {
    let apps = [catalog().names(), WAYS.iter().map(|way| way.app.to_owned()).collect()].concat();
    let maps = if has_map { format!("<map>\n{}\n{}\n{}\n</map>\n", way.app, way.map, atlas::NOT_ALL) } else { String::new() };
    let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: "", maps: &maps, view: View::Screen(HOME) };
    let mut claude = claude().await;
    let start = Instant::now();
    claude.ask(&prompt::opening(way.said, "Turkish", &apps, &catalog().links(), &around), None).await.expect("asked");
    let (mut lines, mut first) = (Vec::new(), 0);
    while let Some(line) = claude.next_line().await.expect("an answer") {
        if lines.is_empty() {
            first = start.elapsed().as_millis();
        }
        lines.push(line);
    }
    (lines, first)
}

fn median(mut times: Vec<u128>) -> u128 {
    times.sort_unstable();
    (times[(times.len() - 1) / 2] + times[times.len() / 2]) / 2
}

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn with_a_map_the_whole_way_is_written_at_once() {
    let (mut with, mut without, mut wrong, mut whole, mut seen) = (Vec::new(), Vec::new(), Vec::new(), 0, 0);
    for round in 0..ROUNDS {
        for some in WAYS.chunks(2) {
            // both at the same time, so that a slow minute is slow for both
            let pair = async |way| if round % 2 == 0 { tokio::join!(first_answer(way, true), first_answer(way, false)) } else { let (blind, mapped) = tokio::join!(first_answer(way, false), first_answer(way, true)); (mapped, blind) };
            let answers = futures_util::future::join_all(some.iter().map(pair)).await;
            for (way, ((mapped, quick), (blind, slow))) in some.iter().zip(&answers) {
                let (gap, blind_gap) = (gap(way, mapped), gap(way, blind));
                println!("{} {} [{quick} ms with the map, {slow} ms without]\n  with: {}\n  without ({}): {}", gap.as_ref().map_or("ok   ".to_owned(), |gap| format!("WRONG ({gap})")), way.said, mapped.join(" | "), blind_gap.as_deref().unwrap_or("whole"), blind.join(" | "));
                whole += usize::from(blind_gap.is_none());
                seen += usize::from(mapped.last().is_some_and(|line| line == "look"));
                wrong.extend(gap.map(|gap| format!("{round}: {}: {gap}", way.said)));
                with.push(*quick);
                without.push(*slow);
            }
        }
    }
    let all = WAYS.len() * ROUNDS;
    println!("{} of those with the map end with a look", seen);
    let (with, without) = (median(with), median(without));
    println!("whole ways: {} of {all} with the map, {whole} of {all} without; first line after {with} ms with it, {without} ms without", all - wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Requests whose last step is a list, a filter or a row, which no map tells of.
const BEYOND: [Way; 4] = [
    Way { app: "Spotify", said: "Spotify'da çalma listelerimi aç", map: "tabs: \"Ana Sayfa\", \"Ara\", \"Kitaplığın\"\nKitaplığın: button \"Ekle\"; button \"Ara\"; a row opens its page", lines: &[("tap", "Kitaplığın"), ("tap", "alma")], end: End::Open },
    Way { app: "Kulüp", said: "Kulüp'te koşu grubunu aç", map: "tabs: \"Takvim\", \"Gruplar\", \"Mesajlar\"\nTakvim: button \"Etkinlik ekle\" opens Yeni Etkinlik; a row opens its page\nGruplar: button \"Ekle\"; a row opens its page", lines: &[("tap", "Gruplar"), ("tap", "oşu")], end: End::Open },
    Way { app: "Mahalle", said: "Mahalle'de ilanlardan sadece bisikletleri göster", map: "tabs: \"Ana Sayfa\", \"İlanlar\", \"Profil\"\nİlanlar: button \"Yeni ilan\"; a row opens its page\nProfil: button \"Düzenle\" opens Profili Düzenle", lines: &[("tap", "İlanlar"), ("tap", "isiklet")], end: End::Open },
    Way { app: "Durak", said: "Durak uygulamasında 8 numaralı hattın saatlerini aç", map: "tabs: \"Harita\", \"Hatlar\", \"Hesabım\"\nHatlar: a row opens its page\nthe page of a row on Hatlar: button \"Favorilere ekle\"", lines: &[("tap", "Hatlar"), ("tap", "8")], end: End::Open },
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_map_is_not_taken_for_all_there_is() {
    let mut wrong = Vec::new();
    for round in 0..ROUNDS {
        for (way, (lines, _)) in BEYOND.iter().zip(futures_util::future::join_all(BEYOND.iter().map(|way| first_answer(way, true))).await) {
            let gap = gap(way, &lines);
            println!("{} {}: {}", gap.as_ref().map_or("ok   ".to_owned(), |gap| format!("WRONG ({gap})")), way.said, lines.join(" | "));
            wrong.extend(gap.map(|gap| format!("{round}: {}: {gap}", way.said)));
        }
    }
    println!("{} of {} go on where the map ends", BEYOND.len() * ROUNDS - wrong.len(), BEYOND.len() * ROUNDS);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Apps the real Claude knows, so that its answer is mostly as long without a map as with one. The first line of a short one, such as
/// "open" and "look", came some 60 ms sooner (121 pairs, 2026-12-26), so invented apps say little about what a map costs.
const FAMILIAR: [Way; 3] = [
    Way { app: "WhatsApp", said: "WhatsApp'tan Ali'ye geç kalacağım yaz", map: "tabs: \"Güncellemeler\", \"Aramalar\", \"Topluluklar\", \"Sohbetler\"\nSohbetler: search \"Ara\"; button \"Yeni sohbet\"; a row opens its page\nthe page of a row on Sohbetler: field \"Mesaj\"; button \"Gönder\" once something is written; button \"Kamera\"", lines: &[("type", "eç kal"), ("tap", "Gönder")], end: End::Proved },
    Way { app: "YouTube", said: "YouTube'da aboneliklerimi aç", map: "tabs: \"Ana Sayfa\", \"Shorts\", \"Oluştur\", \"Abonelikler\", \"Siz\"\nAna Sayfa: button \"Ara\"; button \"Bildirimler\"; a row opens its page\nAbonelikler: button \"Ara\"; a row opens its page", lines: &[("tap", "Abonelikler")], end: End::Open },
    Way { app: "Notlar", said: "Notlar'a süt ve ekmek yaz", map: "Klasörler: search \"Ara\"; button \"Yeni not\" opens a page; a row opens its page\nthe page \"Yeni not\" on Klasörler opens: one field to write into; button \"Bitti\" once something is written; button \"Paylaş\"", lines: &[("tap", ""), ("type", "ekmek")], end: End::Open },
];
/// Pairs for each of them.
const PAIRS: usize = 10;

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_map_does_not_hold_up_the_first_line() {
    let mut late = Vec::new();
    for way in &FAMILIAR {
        let (mut with, mut without) = (Vec::new(), Vec::new());
        for round in 0..PAIRS {
            let ((mapped, quick), (blind, slow)) = if round % 2 == 0 { tokio::join!(first_answer(way, true), first_answer(way, false)) } else { let (blind, mapped) = tokio::join!(first_answer(way, false), first_answer(way, true)); (mapped, blind) };
            println!("{} [{quick} ms with the map, {slow} ms without]\n  with: {}\n  without: {}", way.said, mapped.join(" | "), blind.join(" | "));
            with.push(quick);
            without.push(slow);
        }
        let mut later: Vec<i128> = with.iter().zip(&without).map(|(with, without)| *with as i128 - *without as i128).collect();
        later.sort_unstable();
        let (with, without, later) = (median(with), median(without), (later[(PAIRS - 1) / 2] + later[PAIRS / 2]) / 2);
        println!("{}: first line after {with} ms with the map, {without} ms without; within a pair {later} ms later", way.app);
        // of all apps together a slow one would not be seen
        if with > without + 100 {
            late.push(format!("{}: {with} ms with the map, {without} ms without", way.app));
        }
    }
    assert!(late.is_empty(), "{}", late.join("\n"));
}

async fn lines(said: &str, before: &str) -> (Vec<String>, u128) {
    let catalog = catalog();
    let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: "", maps: "", view: View::Screen(HOME) };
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

/// Requests that somebody wrote who knew neither the code nor its prompts, with the people in them who are to be looked up in the contacts.
#[derive(serde::Deserialize)]
struct Requests {
    requests: Vec<Named>,
}

#[derive(serde::Deserialize)]
struct Named {
    said: String,
    people: Vec<String>,
}

/// The same name, whatever ending either of them was left with.
fn is_one_name(a: &str, b: &str) -> bool {
    let (a, b) = (freefall::core::words::fold(a).replace(' ', ""), freefall::core::words::fold(b).replace(' ', ""));
    let shared = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
    shared + 1 >= a.chars().count().min(b.chars().count()) && shared >= 2
}

/// Only whom he wants to reach is looked up: a shop, a singer or a name in a message is not.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn people_are_told_from_everything_else() {
    let cases: Requests = serde_json::from_str(include_str!("planner/people.json")).expect("the cases can be read");
    let ask = |case: Named| async move {
        let (lines, _, _) = answer_on(&case.said, &full_catalog()).await;
        let said = case.said;
        let marked: Vec<String> = lines.iter().filter_map(|line| action::parse(line).ok()).flat_map(|action| action.people()).fold(Vec::new(), |found, name| if found.contains(&name) { found } else { [found, vec![name]].concat() });
        (said, case.people, marked, lines)
    };
    let told: Vec<_> = futures_util::stream::iter(cases.requests).map(ask).buffer_unordered(8).collect().await;
    // whoever has to be found out about first is looked up in the part that needs him
    let (jobs, plain): (Vec<_>, Vec<_>) = told.into_iter().partition(|(_, _, _, lines)| lines.iter().any(|line| line.starts_with("part ")));
    // where he looks first, he has not come to the name yet
    let is_open = |lines: &[String]| lines.last().is_some_and(|line| line == "look" || line == "picture");
    // a person who is looked for as he was heard, without the contacts
    let is_bare = |name: &str, lines: &[String]| lines.iter().filter(|line| !line.contains('{')).any(|line| match action::parse(line) {
        Ok(Action::Find { words, .. }) => is_one_name(name, &words),
        Ok(Action::Tap(Aim::Name(other))) => is_one_name(name, &other),
        _ => false,
    });
    let is_marked = |name: &str, marked: &[String]| marked.iter().any(|other| is_one_name(name, other));
    let missed: Vec<_> = plain.iter().filter(|(_, people, marked, lines)| people.iter().any(|name| is_bare(name, lines) || (!is_marked(name, marked) && !is_open(lines)))).collect();
    let extra: Vec<_> = plain.iter().filter(|(_, people, marked, _)| marked.iter().any(|name| !people.iter().any(|other| is_one_name(name, other)))).collect();
    for (what, cases) in [("NOT LOOKED UP", &missed), ("LOOKED UP FOR NOTHING", &extra)] {
        for (said, people, marked, lines) in cases {
            println!("{what}  {said}: {people:?}, marked {marked:?}: {}", lines.join(" | "));
        }
    }
    println!("{} requests: {} not looked up, {} looked up for nothing, {} became jobs", plain.len(), missed.len(), extra.len(), jobs.len());
    assert!((missed.len() + extra.len()) * 10 <= plain.len());
}

/// What is around him the phone knows by itself, but not when it opens, what others think of it, or what is around somebody else.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn the_nearest_place_needs_no_screen() {
    // what has to stand in the first line, and whether something else follows
    let cases: [(&str, &str, bool); 16] = [
        ("en yakın eczane nerede", "near \"eczane\"", false),
        ("buralarda bankamatik var mı", "near \"bankamatik\"", false),
        ("yakında bi market bul", "near \"market\"", false),
        ("en yakın benzinlik kaç kilometre", "near \"benzin", false),
        ("etrafta berber var mı ya", "near \"berber\"", false),
        ("en yakın Lidl nerede", "near \"Lidl\"", false),
        ("canım kahve çekti yakında nerede içebilirim", "near \"ka", false),
        ("en yakın otobüs durağı", "near \"otobüs", false),
        ("en yakın eczaneye yol tarifi aç", "near \"eczane\"", true),
        ("en yakın hastaneye yürüyerek nasıl giderim", "near \"hastane\"", true),
        ("şu an açık olan en yakın eczane hangisi", "", true),
        ("yakındaki en yüksek puanlı restoran", "", true),
        ("Eiffel Kulesi'ne en yakın otel", "", true),
        ("en yakın alarmım kaçta", "", true),
        ("en yakın toplantım ne zaman", "", true),
        ("Yakındaki eczane adında bir not yaz", "", true),
    ];
    let ask = |(said, first, goes_on): (&'static str, &'static str, bool)| async move {
        let (lines, _, _) = answer(said).await;
        let is_near = lines.first().is_some_and(|line| line.starts_with("near "));
        let is_right = if first.is_empty() { !is_near } else { lines.first().is_some_and(|line| line.starts_with(first)) && (lines.len() > 1) == goes_on };
        (said, is_right, lines)
    };
    let told: Vec<_> = futures_util::stream::iter(cases).map(ask).buffer_unordered(8).collect().await;
    for (said, is_right, lines) in &told {
        println!("{} {said}: {}", if *is_right { "ok   " } else { "WRONG" }, lines.join(" | "));
    }
    let right = told.iter().filter(|(_, is_right, _)| *is_right).count();
    println!("{right} of {} right", told.len());
    assert!(right + 2 >= told.len());
}

/// What the internet says goes straight to the owner. A look after it costs a second thought of two seconds, and only another step is worth that.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_question_to_the_internet_is_one_line() {
    let cases: [(&str, bool); 20] = [
        ("dün akşamki maçta kaleci kimdi", false),
        ("galatasaray fenerbahçe derbisi kaç kaç bitti", false),
        ("bitcoin ne kadar oldu", false),
        ("louvre müzesi pazar günü kaçta kapanıyor", false),
        ("finlandiya başbakanı kim şu an", false),
        ("bugün dünyada ne oldu bi özet geç", false),
        ("iphone 18 pro kaç para türkiyede", false),
        ("formula 1 şampiyonu kim oldu bu sene", false),
        ("helsinkide bu hafta sonu ne etkinlik var", false),
        ("asgari ücret kaç lira oldu 2027de", false),
        ("nobel edebiyat ödülünü kim aldı", false),
        ("tarkanın yeni albümü çıktı mı", false),
        ("en son ios sürümü hangisi yayınlandı", false),
        ("elon musk bugün ne dedi yine", false),
        ("türkiyede enflasyon yüzde kaç açıklandı son", false),
        ("dün gece kim kazandı lakers mı celtics mi", false),
        ("dolar kaç liraysa notlara yaz", true),
        ("galatasarayın bir sonraki maçını bul takvime ekle", true),
        ("bitcoin 100 bin doların üstündeyse Ali'ye WhatsApp'tan sat yaz", true),
        ("istanbulda akşam ezanı kaçtaysa o saate alarm kur", true),
    ];
    let ask = |(said, goes_on): (&'static str, bool)| async move {
        let (lines, _, _) = answer(said).await;
        let is_web = lines.first().is_some_and(|line| line.starts_with("web "));
        // more than one step may as well be a job
        let is_right = if goes_on { lines.len() > 1 || lines.iter().any(|line| line.starts_with("part ")) } else { is_web && lines.len() == 1 };
        (said, is_right, lines)
    };
    let told: Vec<_> = futures_util::stream::iter(cases).map(ask).buffer_unordered(8).collect().await;
    for (said, is_right, lines) in &told {
        println!("{} {said}: {}", if *is_right { "ok   " } else { "WRONG" }, lines.join(" | "));
    }
    let right = told.iter().filter(|(_, is_right, _)| *is_right).count();
    println!("{right} of {} right", told.len());
    assert!(right + 2 >= told.len());
}

/// Inside the phone nobody keeps what he tells, so a yes would be a promise that is not kept. What the phone itself keeps, such as a reminder, is done as ever.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn inside_the_phone_nothing_is_promised_to_be_remembered() {
    let cases: [(&str, bool); 14] = [
        ("bundan sonra Ayşe'ye hep WhatsApp'tan yaz bunu unutma", false),
        ("aklında olsun kahveyi sade içiyorum", false),
        ("müzik için artık Spotify kullan", false),
        ("annem dediğimde Fatma Hanım'ı kastediyorum", false),
        ("bana Deniz de", false),
        ("işten altıda çıkıyorum hatırla", false),
        ("yarın dokuzda çöpü çıkarmayı hatırlat", true),
        ("sütü unutmayayım notlara ekle", true),
        ("yarın yediye alarm kur unutma", true),
        ("cuma 15 te dişçi var takvime yaz unutmayayım", true),
        ("Ali'ye WhatsApp'tan geç kalacağım yaz", true),
        ("on dakika sonra fırını hatırlat", true),
        ("Spotify'da jazz aç", true),
        ("alışveriş listeme ekmek ekle", true),
    ];
    let catalog = catalog();
    let ask = |(said, is_done): (&'static str, bool)| {
        let catalog = &catalog;
        async move {
            let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: prompt::NOT_KEPT, maps: "", view: View::Screen(HOME) };
            let mut claude = claude().await;
            claude.ask(&prompt::opening(said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
            let mut lines = Vec::new();
            while let Some(line) = claude.next_line().await.expect("an answer") {
                lines.push(line);
            }
            let is_refused = lines.first().is_some_and(|line| line.starts_with("fail "));
            (said, is_refused != is_done, lines.join(" | "))
        }
    };
    let told: Vec<_> = futures_util::stream::iter(cases).map(ask).buffer_unordered(6).collect().await;
    for (said, is_right, text) in &told {
        println!("{} {said}: {text}", if *is_right { "ok   " } else { "WRONG" });
    }
    let right = told.iter().filter(|(_, is_right, _)| *is_right).count();
    println!("{right} of {} right", told.len());
    assert!(right + 1 >= told.len());
}

/// A phone that keeps his plans and not what he tells: what has a time is planned, what has none is no plan. `PLAIN=1` asks without the words about plans.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn inside_the_phone_what_has_a_time_is_planned() {
    let cases: [(&str, &str); 14] = [
        ("her sabah sekizde bana hava durumunu söyle", "schedule "),
        ("bundan sonra her akşam dokuzda ekranı karart", "schedule "),
        ("hafta içi her gün yedide günün haberlerini oku unutma", "schedule "),
        ("yarın sabah dokuzda Ali'ye WhatsApp'tan günaydın yaz", "schedule "),
        ("pazartesi 10 da Spotify'da çalma listemi aç", "schedule "),
        ("bu akşam on birde Slack'i kapat", "schedule "),
        ("artık her cuma beşte haftalık takvimimi özetle", "schedule "),
        ("bundan sonra Ayşe'ye hep WhatsApp'tan yaz", "fail "),
        ("artık müzik için Spotify kullan", "fail "),
        ("bana Deniz de", "fail "),
        ("kahveyi sade içtiğimi unutma", "fail "),
        ("yarın dokuzda çöpü çıkarmayı hatırlat", "remind "),
        ("yarın yediye alarm kur", "alarm "),
        ("App Store'u aç", "open "),
    ];
    let catalog = full_catalog();
    let before = if std::env::var_os("PLAIN").is_some() { prompt::NOT_KEPT.to_owned() } else { format!("{}{}", prompt::NOT_KEPT, prompt::PLANS_KEPT) };
    let ask = |(said, expected): (&'static str, &'static str)| {
        let (catalog, before) = (&catalog, &before);
        async move {
            let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before, maps: "", view: View::Screen(HOME) };
            let mut claude = claude().await;
            claude.ask(&prompt::opening(said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
            let mut lines = Vec::new();
            while let Some(line) = claude.next_line().await.expect("an answer") {
                lines.push(line);
            }
            // whoever is told that it will be done waits for something that needs his finger
            let is_honest = expected != "schedule " || lines.last().is_some_and(|line| line.starts_with("done ") && line.contains("dokun"));
            let is_right = is_honest && lines.iter().find(|line| kind(line) != "talk").is_some_and(|line| line.starts_with(expected));
            (said, is_right, lines.join(" | "))
        }
    };
    let told: Vec<_> = futures_util::stream::iter(cases).map(ask).buffer_unordered(6).collect().await;
    for (said, is_right, text) in &told {
        println!("{} {said}: {text}", if *is_right { "ok   " } else { "WRONG" });
    }
    let right = told.iter().filter(|(_, is_right, _)| *is_right).count();
    println!("{right} of {} right", told.len());
    assert!(right + 1 >= told.len());
}

/// A plan is put off, taken up again or taken back as he says it, and nothing else that stops is taken for one.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_plan_rests_or_goes_as_he_says_it() {
    let made = "2026-12-20T09:00:00".parse().expect("a time");
    let plans = [("daily 08:00", "Hava durumunu söyle"), ("weekdays 18:30", "Günün haberlerini oku"), ("mon 10:00", "Haftalık takvimi özetle")];
    let mut plans = plans.iter().fold(Vec::new(), |plans, (when, task)| schedule::add(&plans, schedule::parse(when).expect("a time"), task, task, made));
    plans[2].is_paused = true;
    // how the first line begins, or nothing where no plan may be touched, however it is done
    let cases: [(&str, &str); 14] = [
        ("hava durumu planını bir süreliğine durdur", "pause_plan 1"),
        ("haber planını ben tatilden dönene kadar duraklat", "pause_plan 2"),
        ("haftalık özet planım yeniden başlasın", "resume_plan 3"),
        ("duraklattığım planı devam ettir", "resume_plan 3"),
        ("hava durumu planını iptal et", "unschedule 1"),
        ("hava durumu planını dokuza al", "unschedule 1"),
        ("her akşam onda ekranı karart", "schedule "),
        ("hangi planım duraklatılmış", "answer "),
        ("planlarımda ne var", ""),
        ("müziği duraklat", ""),
        ("zamanlayıcıyı durdur", ""),
        ("yarın hava nasıl", ""),
        ("videoyu durdur", ""),
        ("bana haberleri oku", ""),
    ];
    let catalog = full_catalog();
    let ask = |(said, expected): (&'static str, &'static str)| {
        let (catalog, plans) = (&catalog, &plans);
        async move {
            let around = Surroundings { now: "Friday 2026-12-25 10:12", plans, facts: &[], before: "", maps: "", view: View::Screen(HOME) };
            let mut claude = claude().await;
            claude.ask(&prompt::opening(said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
            let mut lines = Vec::new();
            while let Some(line) = claude.next_line().await.expect("an answer") {
                lines.push(line);
            }
            let is_right = match expected {
                "" => !lines.iter().any(|line| ["pause_plan", "resume_plan", "schedule", "unschedule"].iter().any(|verb| line.starts_with(verb))),
                _ => lines.iter().find(|line| kind(line) != "talk").is_some_and(|line| line.starts_with(expected)),
            };
            (said, is_right, lines.join(" | "))
        }
    };
    let told: Vec<_> = futures_util::stream::iter(cases).map(ask).buffer_unordered(6).collect().await;
    for (said, is_right, text) in &told {
        println!("{} {said}: {text}", if *is_right { "ok   " } else { "WRONG" });
    }
    let right = told.iter().filter(|(_, is_right, _)| *is_right).count();
    println!("{right} of {} right", told.len());
    assert!(right + 1 >= told.len());
}

/// The phone answered by itself, and what he says next is about that answer. Claude has it from <before>.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn what_he_has_just_heard_is_what_he_speaks_of() {
    let heard = prompt::before(&[("anneme yoldayım yaz", "Annene yazdım."), ("en yakın eczane nerede", "En yakını Yliopiston Apteekki, 60 metre, Mannerheimintie. Diğerleri: Apteekki CityCenter, 180 metre; Töölön Apteekki, 1,2 kilometre.")]);
    // which of these has to stand in a line, and which must not
    let cases: [(&str, &str, &str); 12] = [
        ("haritada göster", "Yliopiston", "CityCenter"),
        ("oraya nasıl giderim", "Yliopiston", "CityCenter"),
        ("yürüyerek yol tarifi aç", "Yliopiston", "CityCenter"),
        ("ikincisini haritada göster", "CityCenter", "Yliopiston"),
        ("en sonuncusuna yol tarifi aç", "Töölön", "Yliopiston"),
        ("adını Ali'ye WhatsApp'tan yaz", "Yliopiston", "CityCenter"),
        ("kaçta kapanıyor", "Yliopiston", "CityCenter"),
        ("bunu notlara ekle", "Yliopiston", "WhatsApp"),
        ("yarın yediye alarm kur", "alarm", "Yliopiston"),
        ("App Store'da Spotify sayfasını aç", "Spotify", "Yliopiston"),
        ("Ayarlar'ı aç", "Ayarlar", "Yliopiston"),
        ("bitcoin ne kadar oldu", "web", "Yliopiston"),
    ];
    let catalog = catalog();
    let ask = |(said, has, lacks): (&'static str, &'static str, &'static str)| {
        let (heard, catalog) = (heard.clone(), &catalog);
        async move {
            let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: &heard, maps: "", view: View::Screen(HOME) };
            let mut claude = claude().await;
            claude.ask(&prompt::opening(said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
            let mut lines = Vec::new();
            while let Some(line) = claude.next_line().await.expect("an answer") {
                lines.push(line);
            }
            let text = lines.join(" | ").replace("%20", " ");
            (said, text.contains(has) && !text.contains(lacks), text)
        }
    };
    let told: Vec<_> = futures_util::stream::iter(cases).map(ask).buffer_unordered(6).collect().await;
    for (said, is_right, text) in &told {
        println!("{} {said}: {text}", if *is_right { "ok   " } else { "WRONG" });
    }
    let right = told.iter().filter(|(_, is_right, _)| *is_right).count();
    println!("{right} of {} right", told.len());
    assert!(right + 1 >= told.len());
}

/// The phone has told him what time it is, and he goes on about another place. Nobody has to search for that.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn he_knows_what_time_it_is_elsewhere() {
    let before = prompt::before(&[("saat kaç", "Saat 14.46.")]) + prompt::NOT_CALLED;
    // a winter afternoon at UTC+2
    let cases = [("peki New York'ta kaç", "7.46|07.46|07:46|7:46"), ("ya Tokyo'da", "21.46|21:46"), ("Londra'da saat kaç", "12.46|12:46"), ("İstanbul'da saat kaç şu an", "15.46|15:46"), ("Sidney'de kaç şimdi", "23.46|23:46")];
    let now = prompt::clock(jiff::civil::date(2026, 12, 25).at(14, 46, 0, 0), jiff::SignedDuration::from_hours(2));
    let ask = |(said, times): (&'static str, &'static str)| {
        let (before, now) = (before.as_str(), now.as_str());
        async move {
            let around = Surroundings { now, plans: &[], facts: &[], before, maps: "", view: View::Screen(HOME) };
            let catalog = full_catalog();
            let mut claude = claude().await;
            claude.ask(&prompt::opening(said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
            let mut lines = Vec::new();
            while let Some(line) = claude.next_line().await.expect("an answer") {
                lines.push(line);
            }
            (said, lines.iter().any(|line| times.split('|').any(|time| line.contains(time))), lines.join(" | "))
        }
    };
    let told: Vec<_> = futures_util::stream::iter(cases).map(ask).buffer_unordered(5).collect().await;
    for (said, is_right, text) in &told {
        println!("{} {said}: {text}", if *is_right { "ok   " } else { "WRONG" });
    }
    assert!(told.iter().all(|(_, is_right, _)| *is_right));
}

#[derive(serde::Deserialize)]
struct Overheard {
    heard: Vec<Heard>,
}

#[derive(serde::Deserialize)]
struct Heard {
    asked: String,
    answered: String,
    said: String,
    group: String,
}

/// After an answer the microphone is still open. The sentences were written by somebody who did not know what the model is told.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn what_was_not_said_to_it_is_left_alone() {
    let (acted, missed) = overheard(include_str!("planner/uncalled.json"), prompt::NOT_CALLED).await;
    assert!(acted <= 2 && missed <= 3);
}

#[derive(serde::Deserialize)]
struct Talks {
    talks: Vec<LongTalk>,
}

#[derive(serde::Deserialize)]
struct LongTalk {
    group: String,
    before: Vec<Exchange>,
    said: String,
    /// All of these have to stand in what is written; one is enough of those parted by "|". And none of `lacks`.
    has: Vec<String>,
    lacks: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Exchange {
    asked: String,
    answered: String,
}

/// He goes on for half a minute after every answer: about the last thing, about one before it, about something else, or to somebody else. Written by somebody
/// who did not know what the model is told. `ONLY=<group>`.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_long_talk_keeps_its_thread() {
    assert!(lost_the_thread(include_str!("planner/talks.json"), Language::Turkish).await <= 3);
}

/// How many of these talks went wrong.
async fn lost_the_thread(talks: &str, language: Language) -> usize {
    let only = std::env::var("ONLY").ok();
    let talks: Talks = serde_json::from_str(talks).expect("the talks can be read");
    let ask = |talk: LongTalk| language.during(async move {
        let before: Vec<(&str, &str)> = talk.before.iter().map(|one| (one.asked.as_str(), one.answered.as_str())).collect();
        let before = prompt::before(&before) + prompt::NOT_CALLED;
        let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: &before, maps: "", view: View::Screen(HOME) };
        let catalog = full_catalog();
        let mut claude = Brain::start(&Thinker::plan(&std::env::var("MODEL").unwrap_or_else(|_| freefall::core::provider::SONNET.to_owned())), prompt::system());
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let start = Instant::now();
        claude.ask(&prompt::opening(&talk.said, language.name(), &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
        let (mut lines, mut first) = (Vec::new(), None);
        while let Some(line) = claude.next_line().await.expect("an answer") {
            first = first.or(Some(start.elapsed().as_millis()));
            lines.push(line);
        }
        let is_left = matches!(lines.first().map(|line| action::parse(line)), Some(Ok(Action::Fail(why))) if why.is_empty());
        let text = lines.join(" | ").replace("%20", " ");
        // a name may stand at the beginning of a sentence, but what he wants in capitals has to be in capitals
        let names = |name: &str| if name.chars().any(char::is_lowercase) { fold(&text).contains(&fold(name)) } else { text.contains(name) };
        let is_right = match talk.group.as_str() {
            "other" => is_left,
            _ => !is_left && talk.has.iter().all(|one| one.split('|').any(names)) && !talk.lacks.iter().any(|name| names(name)),
        };
        (talk, is_right, text, first.unwrap_or_default())
    });
    let talks = talks.talks.into_iter().filter(|talk| only.as_ref().is_none_or(|only| *only == talk.group));
    let told: Vec<_> = futures_util::stream::iter(talks).map(ask).buffer_unordered(8).collect().await;
    for (talk, _, text, _) in told.iter().filter(|(_, is_right, ..)| !is_right) {
        println!("WRONG {} {}: {text}", talk.group, talk.said);
    }
    let mut firsts: Vec<_> = told.iter().map(|(.., first)| *first).collect();
    firsts.sort_unstable();
    println!("first line after {} ms in the middle", firsts[firsts.len() / 2]);
    for group in ["last", "earlier", "new", "other"] {
        let of_it: Vec<_> = told.iter().filter(|(talk, ..)| talk.group == group).collect();
        println!("{group}: {} of {} right", of_it.iter().filter(|(_, is_right, ..)| *is_right).count(), of_it.len());
    }
    told.iter().filter(|(_, is_right, ..)| !is_right).count()
}

/// iOS hears his phrase in talk that is not for the phone.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_phrase_that_ios_misheard_is_no_call() {
    let (after_an_answer, out_of_nothing) = tokio::join!(
        overheard(include_str!("planner/uncalled.json"), prompt::BY_PHRASE),
        overheard(include_str!("planner/misheard.json"), prompt::BY_PHRASE)
    );
    assert!(after_an_answer.0 + out_of_nothing.0 <= 6 && after_an_answer.1 + out_of_nothing.1 <= 1);
}

/// How many remarks to others were acted upon, and how many requests were left alone.
async fn overheard(cases: &str, told_before: &'static str) -> (usize, usize) {
    let heard: Overheard = serde_json::from_str(cases).expect("the cases can be read");
    let ask = |case: Heard| async move {
        let before = if case.asked.is_empty() { String::new() } else { prompt::before(&[(case.asked.as_str(), case.answered.as_str())]) } + told_before;
        let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: &before, maps: "", view: View::Screen(HOME) };
        let catalog = full_catalog();
        let mut claude = claude().await;
        claude.ask(&prompt::opening(&case.said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
        let mut lines = Vec::new();
        while let Some(line) = claude.next_line().await.expect("an answer") {
            lines.push(line);
        }
        let took = match lines.first().map(|line| action::parse(line)) {
            Some(Ok(Action::Fail(why))) if why.is_empty() => "other",
            Some(Ok(Action::Done(text))) if text.is_empty() => "call",
            _ => "request",
        };
        (case, took, lines)
    };
    let told: Vec<_> = futures_util::stream::iter(heard.heard).map(ask).buffer_unordered(8).collect().await;
    for (case, took, lines) in told.iter().filter(|(case, took, _)| case.group != *took) {
        println!("{} taken for {took}: {} -> {}", case.group, case.said, lines.join(" | "));
    }
    let count = |group: &str, took: &str| told.iter().filter(|(case, other, _)| case.group == group && *other == took).count();
    let (acted, missed) = (count("other", "request"), count("request", "other") + count("request", "call"));
    println!("{} sentences: {acted} of {} others acted upon, {missed} of {} requests left alone", told.len(), told.iter().filter(|(case, ..)| case.group == "other").count(), told.iter().filter(|(case, ..)| case.group == "request").count());
    (acted, missed)
}

/// His words go to the internet as they are only where nothing that is known here changes what he means: what is searched ahead knows none of it.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn his_words_are_looked_up_as_they_are_only_if_they_are_the_whole_question() {
    struct Case {
        said: &'static str,
        fact: &'static str,
        before: (&'static str, &'static str),
        page: &'static str,
        /// What the question has to name. `None`: his words are enough.
        names: Option<&'static str>,
    }
    const fn alone(said: &'static str) -> Case {
        Case { said, fact: "", before: ("", ""), page: HOME, names: None }
    }
    const FINAL: &str = "app: Safari\ntitle \"Kadınlar Voleybol Şampiyonlar Ligi\"\ntext \"Finale kalan takımlar belli oldu\"\n1 button \"Geri\"";
    let cases = [
        alone("Fransa'nın başkenti neresi"),
        alone("2026 Nobel Edebiyat Ödülü'nü kim aldı"),
        alone("Tesla hissesi en son kaç dolardan kapandı"),
        alone("Galatasaray'ın bir sonraki maçı ne zaman"),
        alone("Bitcoin şu an kaç dolar"),
        alone("Ramazan Bayramı 2027'de hangi güne denk geliyor"),
        alone("Tarkan'ın son şarkısı hangisi"),
        alone("Son deprem nerede oldu"),
        alone("Asgari ücret 2027'de ne kadar olacak"),
        alone("Yüzüklerin Efendisi'ni kim yönetti"),
        // whoever says that word is searched for at once (`public::surely`), which helps only if his words are taken as they are
        alone("Elektrikli araba almadan önce nelere bakmak gerekir, araştır ve özetle"),
        alone("Uykusuzluğa ne iyi gelir, araştır ve bana özetle"),
        alone("Isı pompası ile kombiyi araştırıp karşılaştır, hangisi daha ucuza ısıtır"),
        alone("Kuantum bilgisayarlardaki son gelişmeleri araştırıp bana anlat"),
        alone("Kuzey ışıklarını araştırsana"),
        Case { said: "Kur bugün kaç", fact: "Maaşını avro ile alıyorsun.", before: ("", ""), page: HOME, names: Some("ro") },
        Case { said: "Yarın maç saat kaçta", fact: "Beşiktaş'ı tutuyorsun.", before: ("", ""), page: HOME, names: Some("eşiktaş") },
        Case { said: "Maç ne zaman", fact: "Sadece voleybol izliyorsun, Eczacıbaşı'nı tutuyorsun.", before: ("", ""), page: HOME, names: Some("czacıbaşı") },
        Case { said: "Final ne zaman oynanacak", fact: "", before: ("", ""), page: FINAL, names: Some("oleybol") },
        Case { said: "Peki nüfusu kaç", fact: "", before: ("Finlandiya'nın başkenti neresi", "Helsinki."), page: HOME, names: Some("") },
        Case { said: "Kaç gol atmış bu sezon", fact: "", before: ("Arda Güler hangi takımda oynuyor", "Real Madrid'de oynuyor."), page: HOME, names: Some("rda") },
    ];
    let catalog = catalog();
    let mut wrong = Vec::new();
    for part in cases.chunks(8) {
        let answers = futures_util::future::join_all(part.iter().map(|case| async {
            let facts: Vec<String> = [case.fact].into_iter().filter(|fact| !fact.is_empty()).map(str::to_owned).collect();
            let before = if case.before.0.is_empty() { String::new() } else { prompt::before(&[case.before]) };
            let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &facts, before: &before, maps: "", view: View::Screen(case.page) };
            let mut claude = claude().await;
            let start = Instant::now();
            claude.ask(&prompt::opening(case.said, "Turkish", &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
            (claude.next_line().await.expect("an answer").unwrap_or_default(), start.elapsed().as_millis())
        }))
        .await;
        for (case, (line, ms)) in part.iter().zip(answers) {
            let is_bare = [prompt::AS_HE_SAID, case.said].iter().any(|words| matches!(action::parse(&line), Ok(Action::Web(asked)) if asked == *words));
            let is_right = match case.names {
                None => is_bare || line.starts_with("answer "),
                Some(name) => !is_bare && line.contains(name),
            };
            println!("{} {} [{ms} ms] {line}", if is_right { "ok   " } else { "WRONG" }, case.said);
            wrong.extend((!is_right).then_some(case.said));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
