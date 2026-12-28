use std::time::Duration;

use jiff::civil::{DateTime, date, datetime};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::*;
use crate::core::atlas;
use crate::core::fact::{New, Source};
use crate::store::tests::Folder;

const TODAY: Date = date(2026, 12, 29);

fn seal() -> Seal {
    Seal::new(&[7; 32])
}

fn at(day: i8) -> DateTime {
    datetime(2026, 12, day, 9, 0, 0, 0)
}

fn habit(pattern: &str, line: &str, last: i8) -> Habit {
    Habit::new(pattern, vec![line.to_owned()], at(last))
}

fn told(memory: &Memory, text: &str, slot: Option<&str>, day: i8) -> Memory {
    let new = New { text: text.into(), slot: slot.map(str::to_owned), name: None, quote: text.into(), source: Source::Said, until: None, is_on_purpose: true };
    fact::learned(memory, &new, date(2026, 12, day))
}

/// What somebody has learned.
#[derive(Clone, Default)]
struct Known {
    habits: Vec<Habit>,
    facts: Memory,
    maps: Atlas,
}

fn package(origin: &str, known: &Known) -> Package {
    Package::new(origin.into(), &known.habits, &known.facts, &known.maps).expect("written")
}

fn put(folder: &Folder, known: &Known) {
    Habits::load_from(&folder.0, &seal()).expect("habits").take_over(known.habits.clone()).expect("written");
    Facts::load_from(&folder.0, &seal()).expect("facts").change(known.facts.clone()).expect("written");
    Maps::load_from(&folder.0, &seal()).expect("maps").forget(known.maps.clone()).expect("written");
}

/// What the stores read there, as they do on the Mac.
fn there(folder: &Folder) -> Known {
    Known {
        habits: Habits::load_from(&folder.0, &seal()).expect("habits").all().to_vec(),
        facts: Facts::load_from(&folder.0, &seal()).expect("facts").now().clone(),
        maps: Maps::load_from(&folder.0, &seal()).expect("maps").now().clone(),
    }
}

fn texts(known: &Known) -> (Vec<String>, Vec<String>, Vec<String>) {
    let sorted = |mut texts: Vec<String>| {
        texts.sort_unstable();
        texts
    };
    let live = known.facts.facts.iter().filter(|fact| fact::is_live(fact, TODAY));
    (sorted(known.habits.iter().map(|habit| format!("{}: {}", habit.pattern, habit.lines[0])).collect()), sorted(live.map(|fact| fact.text.clone()).collect()), sorted(known.maps.maps.iter().map(|map| map.app.clone()).collect()))
}

fn take(folder: &Folder, package: &Package) -> Vec<String> {
    take_in(&folder.0, &seal(), package, TODAY).expect("taken")
}

fn on_the_mac() -> Known {
    let facts = told(&told(&Memory::default(), "Müzik için Spotify kullanıyorsun.", Some("music app"), 10), "Kahveyi sütlü içiyorsun.", None, 12);
    Known { habits: vec![habit("müzik aç", "open \"Spotify\"", 20), habit("* ara", "find \"Safari\" \"*1\"", 25)], facts, maps: atlas::learned(&Atlas::default(), &atlas::tests::a_way_through("fi.pano"), TODAY) }
}

/// What a phone has learned that was alone before.
fn on_the_phone() -> Known {
    let facts = told(&told(&Memory::default(), "Müzik için Deezer kullanıyorsun.", Some("music app"), 20), "Pazarları geç kalkıyorsun.", None, 21);
    Known { habits: vec![habit("müzik aç", "open \"Müzik\"", 5), habit("radyo aç", "open \"Radyo\"", 22)], facts, maps: atlas::learned(&Atlas::default(), &atlas::tests::a_way_through("fi.bir"), TODAY) }
}

#[test]
fn an_empty_phone_has_everything_afterwards_and_nothing_of_it_is_readable() {
    let phone = Folder::new();
    let mac = on_the_mac();
    assert!(take(&phone, &package("a", &mac)).is_empty());
    let known = there(&phone);
    assert_eq!((texts(&known), &known.facts, &known.maps), (texts(&mac), &mac.facts, &mac.maps));
    for name in ["habits", "facts", "maps", "taken"] {
        let file = std::fs::read(phone.0.join(name).with_extension("sealed")).expect("sealed, under its name");
        assert!(!String::from_utf8_lossy(&file).contains("Spotify"), "{name}");
    }
    assert!(!phone.0.join("plans.sealed").exists());
}

#[test]
fn twice_the_same_writes_nothing() {
    let phone = Folder::new();
    put(&phone, &on_the_phone());
    let package = package("a", &on_the_mac());
    take(&phone, &package);
    // every sealing looks different, so a file that was written again shows it
    let files = || ["habits", "facts", "maps", "taken"].map(|name| std::fs::read(phone.0.join(name).with_extension("sealed")).expect("there"));
    let before = files();
    take(&phone, &package);
    assert!(files() == before);
}

#[test]
fn what_he_told_the_phone_last_decides_about_the_habits_of_the_mac_as_well() {
    let phone = Folder::new();
    put(&phone, &on_the_phone());
    take(&phone, &package("a", &on_the_mac()));
    let (habits, facts, maps) = texts(&there(&phone));
    assert_eq!(facts, ["Kahveyi sütlü içiyorsun.", "Müzik için Deezer kullanıyorsun.", "Pazarları geç kalkıyorsun."]);
    // it opened Spotify, which is not true any more
    assert!(!habits.iter().any(|habit| habit.contains("Spotify")), "{habits:?}");
    assert!(habits.contains(&"radyo aç: open \"Radyo\"".to_owned()) && habits.contains(&"* ara: find \"Safari\" \"*1\"".to_owned()), "{habits:?}");
    assert_eq!(maps, ["fi.bir", "fi.pano"]);
}

/// A disk that is full, or an app that is ended, after any of the files.
#[test]
fn whatever_it_ends_after_the_next_try_leads_to_the_same() {
    let (mac, before) = (on_the_mac(), on_the_phone());
    // a second time, with something forgotten on each side since the first
    let mut later = mac.clone();
    later.habits.remove(1);
    later.facts = told(&fact::forgotten(&mac.facts, &[2], date(2026, 12, 28)), "Müzik için Tidal kullanıyorsun.", Some("music app"), 28);
    later.maps = atlas::learned(&Atlas::default(), &atlas::tests::a_way_through("fi.yeni"), TODAY);
    let tried = |stops_at: Option<&str>| {
        let phone = Folder::new();
        put(&phone, &before);
        take(&phone, &package("a", &mac));
        let mut now = there(&phone);
        now.habits.retain(|habit| habit.pattern != "radyo aç");
        put(&phone, &now);
        if let Some(name) = stops_at {
            // nothing can be written where a folder is in the way
            let in_the_way = phone.0.join(name).with_extension("new");
            std::fs::create_dir(&in_the_way).expect("made");
            assert!(take_in(&phone.0, &seal(), &package("a", &later), TODAY).is_err(), "{name}");
            std::fs::remove_dir(&in_the_way).expect("gone");
        }
        take(&phone, &package("a", &later));
        there(&phone)
    };
    let whole = tried(None);
    assert_eq!(texts(&whole).1, ["Müzik için Tidal kullanıyorsun.", "Pazarları geç kalkıyorsun."]);
    assert_eq!(texts(&whole).2, ["fi.bir", "fi.yeni"]);
    for name in ["habits", "maps", "facts", "taken"] {
        let known = tried(Some(name));
        assert_eq!((&known.habits, &known.facts, &known.maps), (&whole.habits, &whole.facts, &whole.maps), "ended before {name}");
    }
}

#[test]
fn what_was_forgotten_on_either_side_stays_so() {
    let phone = Folder::new();
    let mac = on_the_mac();
    take(&phone, &package("a", &mac));
    // on the phone, without a Mac
    let mut known = there(&phone);
    known.habits.retain(|habit| habit.pattern != "* ara");
    known.facts = fact::forgotten(&known.facts, &[2], date(2026, 12, 29));
    known.maps = Atlas::default();
    put(&phone, &known);
    take(&phone, &package("a", &mac));
    assert_eq!(texts(&there(&phone)), texts(&known));
    // and then all of it on the Mac
    let nothing = Known { facts: fact::forgotten(&mac.facts, &[1, 2], date(2026, 12, 29)), ..Known::default() };
    take(&phone, &package("a", &nothing));
    assert_eq!(texts(&there(&phone)), (vec![], vec![], vec![]));
    let left = serde_json::to_string(&there(&phone).facts).expect("written");
    assert!(!left.contains("Spotify") && !left.contains("sütlü"), "{left}");
}

#[test]
fn another_mac_or_one_that_begins_anew_takes_nothing_away() {
    let phone = Folder::new();
    take(&phone, &package("a", &on_the_mac()));
    let before = texts(&there(&phone));
    take(&phone, &package("b", &Known::default()));
    assert_eq!(texts(&there(&phone)), before);
}

#[test]
fn a_file_that_cannot_be_read_stays_as_it_is_and_the_others_are_taken() {
    let phone = Folder::new();
    std::fs::write(phone.0.join("facts.sealed"), b"damaged").expect("written");
    assert_eq!(take(&phone, &package("a", &on_the_mac())), [FACTS]);
    assert_eq!(std::fs::read(phone.0.join("facts.sealed")).expect("there"), b"damaged");
    assert_eq!(Habits::load_from(&phone.0, &seal()).expect("habits").all().len(), 2);
    // once it can be read again it is taken, and nothing counts as forgotten
    std::fs::remove_file(phone.0.join("facts.sealed")).expect("gone");
    assert!(take(&phone, &package("a", &on_the_mac())).is_empty());
    assert_eq!(there(&phone).facts, on_the_mac().facts);
    // nobody knows what was forgotten, so nothing is touched
    std::fs::write(phone.0.join("taken.sealed"), b"damaged").expect("written");
    assert!(take_in(&phone.0, &seal(), &package("a", &Known::default()), TODAY).is_err());
    assert_eq!(there(&phone).facts, on_the_mac().facts);
}

#[test]
fn a_store_from_an_older_version_and_a_kind_from_a_newer_one() {
    let phone = Folder::new();
    // before there were other ways of saying it, and before files were sealed
    std::fs::write(phone.0.join("habits.json"), r#"[{"pattern":"radyo aç","lines":["open \"Radyo\""],"failed":0,"last":"2026-12-01T09:00:00"}]"#).expect("written");
    let mut newer = package("a", &on_the_mac());
    newer.maps = serde_json::json!({ "maps": "in another form" });
    assert_eq!(take(&phone, &newer), [MAPS]);
    assert_eq!(texts(&there(&phone)).0.len(), 3);
    // a Mac that has less to say
    let less: Package = serde_json::from_str(r#"{"origin":"a","ways":[]}"#).expect("read");
    let before = texts(&there(&phone));
    assert_eq!(take(&phone, &less), [HABITS, FACTS, MAPS]);
    assert_eq!(texts(&there(&phone)), before);
}

/// `Keeper::recount` leaves the habits alone when what was only counted comes or goes, and so does this.
#[test]
fn a_habit_that_both_sides_have_outlives_a_guess() {
    let guess = |text: &str| Memory { facts: vec![Fact { id: 1, text: text.into(), slot: Some("music app".into()), name: None, quote: "son 7 günde 5 gün".into(), source: Source::Counted, since: date(2026, 12, 10), until: None, ended: None, is_locked: false }], gone: Vec::new(), last_id: 1 };
    let habits = vec![habit("müzik aç", "open \"Spotify\"", 20)];
    for (first, then) in [(guess("Müzik için çoğunlukla Spotify açıyorsun."), Memory::default()), (Memory::default(), guess("Müzik için çoğunlukla Deezer açıyorsun."))] {
        let phone = Folder::new();
        for facts in [first, then] {
            take(&phone, &package("a", &Known { habits: habits.clone(), facts, ..Known::default() }));
            assert_eq!(there(&phone).habits, habits);
        }
    }
}

/// A round that stopped, and only then he forgets it on the Mac.
#[test]
fn what_he_forgets_after_a_round_that_stopped_does_not_stay() {
    let mac = on_the_mac();
    for name in ["habits", "maps", "facts", "taken"] {
        let phone = Folder::new();
        put(&phone, &on_the_phone());
        let in_the_way = phone.0.join(name).with_extension("new");
        std::fs::create_dir(&in_the_way).expect("made");
        assert!(take_in(&phone.0, &seal(), &package("a", &mac), TODAY).is_err());
        std::fs::remove_dir(&in_the_way).expect("gone");
        let nothing = Known { facts: fact::forgotten(&mac.facts, &[1, 2], TODAY), ..Known::default() };
        take(&phone, &package("a", &nothing));
        let (habits, facts, maps) = texts(&there(&phone));
        assert!(!habits.iter().any(|habit| habit.starts_with("* ara")) && !facts.iter().any(|fact| fact.contains("sütlü")) && maps == ["fi.bir"], "stopped at {name}: {habits:?} {facts:?} {maps:?}");
    }
}

/// Two sides that learn and forget by chance, with the switch turned on now and then and a disk that refuses now and then. What he forgot anywhere is nowhere after the
/// next whole round, and what nobody forgot is on the phone.
#[test]
fn whatever_happens_in_any_order_nothing_comes_back_and_nothing_is_lost() {
    const THINGS: usize = 5;
    const NAMES: [&str; THINGS] = ["elma", "kalem", "defter", "çorap", "şemsiye"];
    let (text, pattern) = (|thing: usize| format!("Listende {} var.", NAMES[thing]), |thing: usize| format!("{} listesini göster", NAMES[thing]));
    let learn = |known: &Known, thing: usize, day: i8| Known { habits: habit::learned(&known.habits, &pattern(thing), vec![format!("look {thing}")], at(day)), facts: told(&known.facts, &text(thing), None, day), ..known.clone() };
    let forget = |known: &Known, thing: usize, day: i8| {
        let ids: Vec<u32> = known.facts.facts.iter().filter(|fact| fact.text == text(thing)).map(|fact| fact.id).collect();
        Known { habits: habit::forgotten(&known.habits, &pattern(thing)), facts: fact::forgotten(&known.facts, &ids, date(2026, 12, day)), ..known.clone() }
    };
    // the habit and the fact of a thing
    let has = |known: &Known, thing: usize| [known.habits.iter().any(|habit| habit.pattern == pattern(thing)), known.facts.facts.iter().any(|fact| fact.text == text(thing))];
    for seed in 0..20_u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut chance = |of: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % of as u64).expect("small")
        };
        let (phone, mut mac, mut story) = (Folder::new(), Known::default(), Vec::new());
        // whether it is to be there after the next whole round. Nobody teaches the Mac again what he has forgotten here
        let mut is_wanted = [[false; 2]; THINGS];
        let mut was_forgotten = [false; THINGS];
        for day in 1..=25 {
            let thing = chance(THINGS);
            match chance(6) {
                0 | 1 if !was_forgotten[thing] => {
                    (mac, is_wanted[thing]) = (learn(&mac, thing, day), [true; 2]);
                    story.push(format!("Mac learns {thing}"));
                }
                2 if has(&mac, thing) == [true; 2] => {
                    (mac, is_wanted[thing], was_forgotten[thing]) = (forget(&mac, thing, day), [false; 2], true);
                    story.push(format!("Mac forgets {thing}"));
                }
                3 if has(&there(&phone), thing) != [false; 2] => {
                    let known = there(&phone);
                    for (is_wanted, was_there) in is_wanted[thing].iter_mut().zip(has(&known, thing)) {
                        *is_wanted &= !was_there;
                    }
                    was_forgotten[thing] = true;
                    put(&phone, &forget(&known, thing, day));
                    story.push(format!("phone forgets {thing}"));
                }
                4 => {
                    let name = ["habits", "facts", "taken"][chance(3)];
                    let in_the_way = phone.0.join(name).with_extension("new");
                    std::fs::create_dir(&in_the_way).expect("made");
                    let is_whole = take_in(&phone.0, &seal(), &package("a", &mac), date(2026, 12, day)).is_ok();
                    std::fs::remove_dir(&in_the_way).expect("gone");
                    story.push(format!("a round that may stop at {name}, whole: {is_whole}"));
                }
                _ => {
                    take_in(&phone.0, &seal(), &package("a", &mac), date(2026, 12, day)).expect("taken");
                    story.push("a round".into());
                    let known = there(&phone);
                    for (thing, is_wanted) in is_wanted.iter().enumerate() {
                        assert_eq!(has(&known, thing), *is_wanted, "{thing}, seed {seed}: {story:?}");
                    }
                }
            }
        }
    }
}

// On the way

fn long() -> Known {
    Known { habits: (0..400).map(|number| habit(&format!("{number}. listeyi göster"), &"find \"Notlar\" \"liste\" ".repeat(20), 20)).collect(), ..on_the_mac() }
}

/// The app at the other end: answers each piece as the engine does, and does this with every message before.
async fn app(stream: tokio::io::DuplexStream, folder: &Folder, mut on: impl FnMut(&Value) -> Option<&'static str>) -> u32 {
    let (reader, mut writer) = tokio::io::split(stream);
    let (mut lines, mut gathering, mut last) = (BufReader::new(reader).lines(), Gathering::default(), 0);
    while let Ok(Some(line)) = lines.next_line().await {
        let line: Value = serde_json::from_str(&line).expect("json");
        if line["type"] == "leaving" {
            break;
        }
        if let Some(say) = on(&line) {
            if say.is_empty() {
                break;
            }
            writer.write_all(format!("{say}\n").as_bytes()).await.expect("said");
        }
        let piece = Piece::deserialize(&line).expect("a piece");
        last = piece.part;
        let mut took = piece.answer(Went::Next);
        match gathering.add(piece) {
            Gathered::NotYet => {}
            Gathered::Whole(package) => (took.went, took.left) = (Went::Kept, take(folder, &package)),
            Gathered::Broken => took.went = Went::Refused,
        }
        writer.write_all(format!("{}\n", took.line()).as_bytes()).await.expect("said");
    }
    last
}

#[tokio::test]
async fn it_goes_piece_by_piece_and_is_there_whole() {
    let (phone, (mac_end, app_end)) = (Folder::new(), tokio::io::duplex(1024));
    let mut mac = Companion::for_a_test(mac_end);
    let mut load = Load::new(&package("a", &long())).expect("packed");
    let pieces = load.pieces().len();
    assert!(pieces > 3, "{pieces}");
    let (reply, last) = tokio::join!(async {
        let reply = load.go_on(&mut mac).await;
        mac.send(ToApp::Leaving);
        drop(mac);
        reply
    }, app(app_end, &phone, |_| None));
    assert_eq!((reply, last as usize + 1), (Reply::Kept { left: Vec::new() }, pieces));
    assert_eq!(texts(&there(&phone)), texts(&long()));
}

#[tokio::test]
async fn a_line_that_ends_in_the_middle_changes_nothing() {
    let (phone, (mac_end, app_end)) = (Folder::new(), tokio::io::duplex(1024));
    put(&phone, &on_the_phone());
    let mut mac = Companion::for_a_test(mac_end);
    let mut load = Load::new(&package("a", &long())).expect("packed");
    let (reply, _) = tokio::join!(load.go_on(&mut mac), app(app_end, &phone, |line| (line["part"] == 2).then_some("")));
    assert_eq!(reply, Reply::Gone);
    assert_eq!(texts(&there(&phone)), texts(&on_the_phone()));
}

#[tokio::test]
async fn what_he_does_meanwhile_is_heard_and_the_next_piece_still_comes_once() {
    let (phone, (mac_end, app_end)) = (Folder::new(), tokio::io::duplex(1024));
    let mut mac = Companion::for_a_test(mac_end);
    let mut load = Load::new(&package("a", &long())).expect("packed");
    let mut seen = Vec::new();
    let forget = r#"{"type":"memory","correction":{"do":"forget","id":"fact:1"}}"#;
    let (reply, _) = tokio::join!(async {
        let first = load.go_on(&mut mac).await;
        assert!(matches!(first, Reply::Other(FromApp::Memory { .. })), "{first:?}");
        // it was forgotten, so what is sent begins anew without it
        let less = Known { facts: fact::forgotten(&long().facts, &[1], TODAY), ..long() };
        load = Load::new(&package("a", &less)).expect("packed");
        let reply = load.go_on(&mut mac).await;
        mac.send(ToApp::Leaving);
        drop(mac);
        reply
    }, app(app_end, &phone, |line| {
        seen.push(line["part"].as_u64().expect("a number"));
        (seen.len() == 2).then_some(forget)
    }));
    assert_eq!(reply, Reply::Kept { left: Vec::new() });
    assert_eq!(texts(&there(&phone)).1, ["Kahveyi sütlü içiyorsun."]);
    assert_eq!(seen[..4], [0, 1, 0, 1]);
}

#[tokio::test(start_paused = true)]
async fn whoever_stops_waiting_and_goes_on_sends_no_piece_twice() {
    let (mac_end, app_end) = tokio::io::duplex(1 << 20);
    let mut mac = Companion::for_a_test(mac_end);
    let mut load = Load::new(&package("a", &on_the_mac())).expect("packed");
    for _ in 0..2 {
        assert!(tokio::time::timeout(Duration::from_secs(1), load.go_on(&mut mac)).await.is_err());
    }
    drop(mac);
    let mut lines = BufReader::new(app_end).lines();
    assert!(lines.next_line().await.expect("a line").is_some() && lines.next_line().await.expect("the end").is_none());
}

#[test]
fn pieces_that_do_not_belong_together_are_no_package() {
    let pieces = |known: &Known| Load::new(&package("a", known)).expect("packed").pieces;
    let (one, other) = (pieces(&long()), pieces(&Known { habits: long().habits[1..].to_vec(), ..long() }));
    let last_is_broken = |order: Vec<Piece>| {
        let mut gathering = Gathering::default();
        let mut last = Gathered::NotYet;
        for piece in order {
            last = gathering.add(piece);
        }
        matches!(last, Gathered::Broken)
    };
    // one is missing, one comes twice, one is of something else, nothing came before, one was changed
    assert!(last_is_broken(vec![one[0].clone(), one[2].clone()]));
    assert!(last_is_broken(vec![one[0].clone(), one[1].clone(), one[1].clone()]));
    assert!(last_is_broken(vec![one[0].clone(), other[1].clone()]));
    assert!(last_is_broken(vec![one[1].clone()]));
    let changed = Piece { text: STANDARD.encode(b"{}"), ..one[1].clone() };
    assert!(last_is_broken([vec![one[0].clone(), changed], one[2..].to_vec()].concat()));
    // no end
    assert!(last_is_broken(vec![Piece { of: MOST_PIECES + 1, ..one[0].clone() }]));
    // the first one begins anew
    assert!(!last_is_broken([vec![other[0].clone(), other[1].clone()], one].concat()));
}

#[test]
#[ignore = "measures"]
fn how_long_the_most_takes() {
    let words = ["listeyi", "haritayı", "takvimi", "notları", "albümü", "sohbeti", "sayfayı", "kanalı"];
    let habits: Vec<Habit> = (0..400).flat_map(|number| {
        let origin = habit(&format!("{} {number} numaralı *'yi göster", words[number % 8]), "find \"Notlar\" \"*1\"", 1 + (number % 28) as i8);
        let others = (0..6).map(|way| Habit { pattern: format!("{} {number} {way} tane *'yi aç", words[(number + way) % 8]), of: Some(origin.pattern.clone()), ..origin.clone() }).collect::<Vec<_>>();
        [vec![origin], others].concat()
    }).collect();
    let facts = (0..500).fold(Memory::default(), |memory, number| Memory { last_id: number + 1, facts: [memory.facts, vec![Fact { id: number + 1, text: format!("{} için Uygulama{number} kullanıyorsun.", words[number as usize % 8]), slot: Some(format!("slot {number}")), name: None, quote: "dedim".into(), source: Source::Said, since: TODAY, until: None, ended: None, is_locked: false }]].concat(), ..memory });
    let known = Known { habits, facts, maps: Atlas::default() };
    let phone = Folder::new();
    let load = Load::new(&package("a", &known)).expect("packed");
    println!("{} bytes, {} pieces", load.bytes, load.pieces().len());
    for turn in ["empty", "again"] {
        let start = std::time::Instant::now();
        take(&phone, &package("a", &known));
        println!("{turn}: {:?}", start.elapsed());
    }
    let other = Known { facts: Memory { facts: known.facts.facts[..250].to_vec(), ..known.facts.clone() }, habits: known.habits[..1400].to_vec(), ..known.clone() };
    let start = std::time::Instant::now();
    take(&phone, &package("a", &other));
    println!("half forgotten: {:?}", start.elapsed());
}
