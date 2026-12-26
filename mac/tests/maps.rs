//! A way through an app that nobody knows is found once, look by look, and is told the next time. On the simulated phone, with the
//! agent and the maps as they are.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use freefall::agent::Outcome;
use freefall::core::atlas::Atlas;
use freefall::keeper::mapped;
use jiff::civil::Date;
use phone::World;
use phone::request::{Team, carry_out};
use tokio::sync::mpsc;

/// Whoever does not know the app looks after every line or two.
const LOOKING: [&[&str]; 4] = [&["open \"pano\"", "look"], &["tap \"Oluştur\"", "look"], &["type \"Metin\" \"Kar yağdı\"", "look"], &["tap \"Paylaş\"", "expect \"Kar yağdı\"", "done \"Paylaştım.\""]];
const WHOLE: &[&str] = &["open \"pano\"", "tap \"Oluştur\"", "type \"Metin\" \"Yine kar\"", "tap \"Paylaş\"", "expect \"Yine kar\"", "done \"Paylaştım.\""];

const MAP: &str = "<map>\npano\ntabs: \"Akış\", \"Profil\"\nAkış: button \"Oluştur\" opens Yeni Gönderi\nYeni Gönderi: field \"Metin\"; button \"Paylaş\" once something is written opens Akış\n(not in this map: filters, lists and buttons inside the pages, which have their usual names)\n</map>\n";

/// Somebody who thinks like this, and an owner who agrees and is counted.
fn team(claude: &[&'static [&'static str]], atlas: &Atlas) -> (Team, mpsc::UnboundedReceiver<()>) {
    let mut team = Team::new(claude[0], &["not asked"]);
    claude[1..].iter().for_each(|lines| team.claude.then(lines));
    let (ask, mut questions) = mpsc::unbounded_channel::<(_, tokio::sync::oneshot::Sender<bool>)>();
    let (count, asked) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some((_, reply)) = questions.recv().await {
            let _ = (count.send(()), reply.send(true));
        }
    });
    (team.owner, team.atlas) = (Some(ask), atlas.clone());
    (team, asked)
}

fn count(asked: &mut mpsc::UnboundedReceiver<()>) -> usize {
    std::iter::from_fn(|| asked.try_recv().ok()).count()
}

#[tokio::test(start_paused = true)]
async fn a_way_that_was_looked_for_once_is_written_at_once_the_next_time() {
    let world = World::new();
    let (mut first, mut questions) = team(&LOOKING, &Atlas::default());
    let report = carry_out(&world, "Pano'da kar yağdı diye paylaş", Vec::new(), &mut first).await;
    assert_eq!((report.outcome.clone(), report.thoughts, world.count("paylaşıldı: Kar yağdı")), (Outcome::Done("Paylaştım.".into()), 4, 1));
    assert!(first.claude.asked.iter().all(|asked| !asked.contains("<map>")));
    let atlas = mapped(&Atlas::default(), &report, Date::default());
    // another sentence about the same app
    let (mut second, mut more) = team(&[WHOLE], &atlas);
    let report = carry_out(&world, "Pano'ya yine kar yaz", Vec::new(), &mut second).await;
    assert_eq!((report.outcome.clone(), report.thoughts, world.count("paylaşıldı: Yine kar")), (Outcome::Done("Paylaştım.".into()), 1, 1));
    assert!(second.claude.asked[0].contains(&format!("{MAP}<screen>")), "{}", second.claude.asked[0]);
    // what everybody will see he is asked about as before, map or not
    assert_eq!((count(&mut questions), count(&mut more)), (1, 1));
    // walked at full speed the map stays as it is
    let told = |atlas: &Atlas| freefall::core::atlas::describe(atlas, phone::BOARD, "pano").unwrap_or_default() + "\n";
    let atlas = mapped(&atlas, &report, Date::default());
    assert_eq!(told(&atlas), MAP.replace("opens Akış", "opens Akış; button \"Vazgeç\""));
}

#[tokio::test(start_paused = true)]
async fn a_map_is_told_once_and_only_when_its_app_is_there() {
    let world = World::new();
    let (mut first, _questions) = team(&LOOKING, &Atlas::default());
    let report = carry_out(&world, "Pano'da kar yağdı diye paylaş", Vec::new(), &mut first).await;
    let atlas = mapped(&Atlas::default(), &report, Date::default());
    // he names no app, so nobody can know which one it will be
    let (mut second, _questions) = team(&LOOKING, &atlas);
    world.look_elsewhere();
    carry_out(&world, "Kar yağdığını herkese duyur", Vec::new(), &mut second).await;
    let maps: Vec<usize> = second.claude.asked.iter().map(|asked| asked.matches("<map>").count()).collect();
    assert_eq!(maps, [0, 1, 0, 0]);
}

#[tokio::test(start_paused = true)]
async fn the_people_in_an_app_are_not_on_its_map() {
    let world = World::new();
    let ways: [&[&str]; 3] = [
        &["open \"WhatsApp\"", "tap \"Ali\"", "look"],
        &["open \"WhatsApp\"", "tap \"Ayşe\"", "type \"Mesaj\" \"Yoldayım\"", "look"],
        &["open \"pano\"", "tap \"Profil\"", "look"],
    ];
    let mut atlas = Atlas::default();
    for _ in 0..3 {
        for way in ways {
            let (mut team, _questions) = team(&[way, &["done \"Tamam.\""]], &atlas);
            let report = carry_out(&world, "Bana bak", Vec::new(), &mut team).await;
            assert_eq!(report.outcome, Outcome::Done("Tamam.".into()));
            atlas = mapped(&atlas, &report, Date::default());
        }
    }
    let kept = serde_json::to_string(&atlas).expect("written");
    assert!(kept.contains("Mesaj") && kept.contains("Profil") && kept.contains("Ayarlar"), "{kept}");
    for his in ["Ali", "Ayşe", "Selam", "Yoldayım", "Selin", "Kaya", "Usta"] {
        assert!(!kept.contains(his), "{his} in {kept}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_button_an_update_has_renamed_is_unlearned_by_missing_it() {
    let world = World::new();
    let (mut first, _questions) = team(&LOOKING, &Atlas::default());
    let report = carry_out(&world, "Pano'da kar yağdı diye paylaş", Vec::new(), &mut first).await;
    let mut atlas = mapped(&Atlas::default(), &report, Date::default());
    let told = |atlas: &Atlas| freefall::core::atlas::describe(atlas, phone::BOARD, "pano").unwrap_or_default();
    assert!(told(&atlas).contains("\"Oluştur\""));
    world.renames_its_button("Ekle");
    // whoever goes by the map does not find it, looks, and presses what is there now
    const STALE: [&[&str]; 2] = [&["open \"pano\"", "tap \"Oluştur\""], &["tap \"Ekle\"", "type \"Metin\" \"Yine kar\"", "tap \"Paylaş\"", "expect \"Yine kar\"", "done \"Paylaştım.\""]];
    for is_last in [false, true] {
        world.look_elsewhere();
        let (mut team, _questions) = team(&STALE, &atlas);
        let report = carry_out(&world, "Pano'ya yine kar yaz", Vec::new(), &mut team).await;
        assert_eq!((report.outcome.clone(), report.thoughts), (Outcome::Done("Paylaştım.".into()), 2));
        atlas = mapped(&atlas, &report, Date::default());
        assert_eq!(told(&atlas).contains("\"Oluştur\""), !is_last, "{}", told(&atlas));
    }
    assert!(told(&atlas).contains("Akış: button \"Ekle\" opens Yeni Gönderi"), "{}", told(&atlas));
}
