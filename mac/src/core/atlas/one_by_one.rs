//! `without` as it was when every name was asked about wherever it stood, and every map was built anew. It is slow and plain to see,
//! and what is faster has to give the same atlas, on many made by chance.

use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};

use super::*;

// As it was, word for word

fn reachable_as_it_was(map: Map) -> Map {
    let leads: Vec<&Called> = map.places.iter().flat_map(|place| &place.controls).filter_map(|control| control.leads_to.as_ref()).collect();
    let is_reached = |place: &&Place| !matches!(place.called, Called::Behind { .. }) || leads.iter().any(|to| to.is(&place.called));
    let places: Vec<Place> = map.places.iter().filter(is_reached).cloned().collect();
    if places.len() == map.places.len() { map } else { reachable_as_it_was(Map { places, ..map }) }
}

fn without_as_it_was(atlas: &Atlas, his: &Said) -> Atlas {
    let is_his = |called: &Called| called.names().iter().any(|name| his.has(name));
    let control = |control: &Control| Control { leads_to: control.leads_to.clone().filter(|to| !is_his(to)), ..control.clone() };
    let place = |place: &Place| Place { controls: place.controls.iter().filter(|control| !his.has(&control.sign.name)).map(control).collect(), ..place.clone() };
    let map = |map: &Map| reachable_as_it_was(Map {
        tabs: map.tabs.iter().filter(|tab| !his.has(&tab.name)).cloned().collect(),
        places: map.places.iter().filter(|other| !is_his(&other.called)).map(place).collect(),
        ..map.clone()
    });
    Atlas { maps: atlas.maps.iter().map(map).collect() }
}

// Atlases and texts made by chance

/// What many apps call their things, in the spellings that are easy to get wrong. The empty one is the name of a row.
const SHARED: [&str; 24] = [
    "", "Kamera", "Ayarlar", "Akış", "AKIŞ", "Profil", "İletiler", "iletiler", "Işık", "ışık", "Isik", "Favorilere ekle", "Yeni sohbet", "Destek grubu", "sendButton", "Annem'in notu", "Ali Usta",
    "Elif", "Vitrin", "Diziler", "DİZİLER", "...", "Ara", "Paylaş",
];

/// Texts that make some of the shared names his, or nearly do.
const TELLING: [&str; 22] = [
    "Kamera", "destek grubuna geç kalacağım yaz", "Destek Grubu", "Ali'ye yaz", "Ali Ustaya uğra", "elif", "Elif'in doğum günü", "İLETİLER", "Vitrine bak", "vitrin", "Bunu favorilere ekle",
    "favorilere ekle", "Annemin notunu oku", "IŞIK", "yeni sohbette", "send button", "Hesap kaydı\nsüt aldım", "—", "", "   ", "Akışa bak", "Dizileri göster",
];

/// Texts that name nothing that is in any atlas.
const SILENT: [&str; 6] = ["Kahveyi sütlü içiyorsun.", "yarın sabah koş", "zzzz qqqq", "12:30", "müzik aç", "\n\n"];

fn name(rng: &mut StdRng, app: usize) -> String {
    // a name that only this app has, so that one map can be touched and no other
    if rng.random_ratio(1, 8) { format!("Özel{app}") } else { (*SHARED.choose(rng).expect("a name")).to_owned() }
}

fn called(rng: &mut StdRng, app: usize, depth: usize) -> Called {
    match rng.random_range(0..if depth < 2 { 7 } else { 3 }) {
        0 => Called::First,
        1 => Called::Found,
        2 | 3 => Called::Page(name(rng, app)),
        4 => Called::Row(Box::new(called(rng, app, depth + 1))),
        _ => Called::Behind { from: Box::new(called(rng, app, depth + 1)), button: name(rng, app) },
    }
}

fn control(rng: &mut StdRng, app: usize, places: &[Called]) -> Control {
    let kinds = [Kind::Tab, Kind::Search, Kind::Field, Kind::Switch, Kind::Button, Kind::Row];
    let sign = Sign { kind: *kinds.choose(rng).expect("a kind"), name: name(rng, app) };
    // most lead to a page of the map, so that pages are behind something and get lost with it
    let leads_to = match rng.random_range(0..6) {
        0..3 => places.choose(rng).cloned(),
        3 => Some(called(rng, app, 0)),
        _ => None,
    };
    let seen = [State::default(), State { is_written: true, has_keyboard: rng.random() }].into_iter().filter(|_| rng.random()).collect();
    Control { sign, edge: Edge::Page, is_up: rng.random(), visits: rng.random_range(0..5), is_proven: rng.random(), missed: rng.random_range(0..2), seen, leads_to }
}

fn map(rng: &mut StdRng, app: usize, places: usize, controls: usize) -> Map {
    let called: Vec<Called> = (0..places).map(|_| called(rng, app, 0)).collect();
    let places = called.iter().map(|one| Place { called: one.clone(), controls: (0..rng.random_range(0..=controls)).map(|_| control(rng, app, &called)).collect(), visits: rng.random_range(0..9) }).collect();
    let tabs = (0..rng.random_range(0..5)).map(|_| Tab { name: name(rng, app), is_declared: rng.random(), missed: 0 }).collect();
    let bar = rng.random_ratio(1, 4).then(|| Bar { print: format!("{app}"), visits: 1, pages: BTreeSet::from([name(rng, app)]) });
    Map { app: format!("app.{app}"), tabs, bar, places, last: jiff::civil::date(2026, 12, 1) }
}

fn atlas(rng: &mut StdRng) -> Atlas {
    let many = *[0, 1, 3, 8, 40, 45].choose(rng).expect("a number");
    // few places and controls leave some maps without a name that is his
    let (places, controls) = if rng.random() { (rng.random_range(0..=3), rng.random_range(0..=3)) } else { (MOST_PLACES, MOST_CONTROLS) };
    Atlas { maps: (0..many).map(|app| map(rng, app, places, controls)).collect() }
}

/// So many texts, of which so many may name something.
fn texts(rng: &mut StdRng, many: usize, telling: usize, apps: usize) -> Vec<String> {
    let mut texts: Vec<String> = (0..many).map(|_| (*SILENT.choose(rng).expect("a text")).to_owned()).collect();
    for text in texts.iter_mut().take(telling) {
        *text = if apps > 0 && rng.random_ratio(1, 3) { format!("Özel{} aç", rng.random_range(0..apps)) } else { (*TELLING.choose(rng).expect("a text")).to_owned() };
    }
    texts
}

#[test]
fn asking_about_each_name_once_leaves_the_same_atlas() {
    // how many of the atlases had none, some and all of their maps changed, and how often a page was behind nothing before anything was taken
    let (mut none, mut some, mut all, mut were_unreachable) = (0, 0, 0, 0);
    for seed in 0..150 {
        let mut rng = StdRng::seed_from_u64(seed);
        let atlas = atlas(&mut rng);
        // the old way takes long with many texts, so they come more rarely
        let many = if seed % 10 == 9 { 500 } else { [0, 5, 40][seed as usize % 3] };
        let telling = *[0, 1, 2, 5, 500].choose(&mut rng).expect("a number");
        let texts = texts(&mut rng, many, telling, atlas.maps.len());
        let his = Said::new(&texts.iter().map(String::as_str).collect::<Vec<_>>());
        let after = without(&atlas, &his);
        assert_eq!(after, without_as_it_was(&atlas, &his), "seed {seed}: {texts:?}");
        let tidy = without_as_it_was(&atlas, &Said::default());
        were_unreachable += usize::from(tidy != atlas);
        let changed = tidy.maps.iter().zip(&after.maps).filter(|(before, after)| before != after).count();
        match changed {
            0 => none += 1,
            changed if changed == atlas.maps.len() => all += 1,
            _ => some += 1,
        }
    }
    assert!(none > 20 && some > 20 && all > 20 && were_unreachable > 20, "{none} {some} {all} {were_unreachable}");
}

/// Each place where a name can stand, with nothing else in the map that is his.
#[test]
fn a_name_is_found_wherever_it_stands() {
    let mine = "Koskela".to_owned();
    let button = |name: &str, leads_to: Option<Called>| Control { sign: Sign { kind: Kind::Button, name: name.to_owned() }, edge: Edge::Page, is_up: true, visits: 1, is_proven: false, missed: 0, seen: BTreeSet::new(), leads_to };
    let place = |called: Called, controls: Vec<Control>| Place { called, controls, visits: 1 };
    let behind = |from: &str, button: &str| Called::Behind { from: Box::new(Called::Page(from.to_owned())), button: button.to_owned() };
    let map = |tabs: &[&str], places: Vec<Place>| Map { app: APP.to_owned(), tabs: tabs.iter().map(|name| Tab { name: (*name).to_owned(), is_declared: true, missed: 0 }).collect(), bar: None, places, last: jiff::civil::date(2026, 12, 1) };
    const APP: &str = "fi.pano";
    let held = [
        map(&[&mine], Vec::new()),
        map(&[], vec![place(Called::Page(mine.clone()), Vec::new())]),
        map(&[], vec![place(Called::Row(Box::new(Called::Page(mine.clone()))), Vec::new())]),
        map(&[], vec![place(behind(&mine, "Kamera"), Vec::new())]),
        map(&[], vec![place(behind("Akış", &mine), Vec::new())]),
        map(&[], vec![place(Called::First, vec![button(&mine, None)])]),
        map(&[], vec![place(Called::First, vec![button("Kamera", Some(Called::Page(mine.clone())))])]),
        map(&[], vec![place(Called::First, vec![button("Kamera", Some(behind("Akış", &mine)))])]),
    ];
    for (at, map) in held.into_iter().enumerate() {
        let atlas = Atlas { maps: vec![map] };
        let his = Said::new(&["Koskela'yı ara"]);
        let after = without(&atlas, &his);
        assert_eq!(after, without_as_it_was(&atlas, &his), "place {at}");
        assert!(!serde_json::to_string(&after).expect("written").contains(&mine), "place {at}");
    }
}
