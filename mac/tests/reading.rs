//! Reading what is longer than a screen: what comes of `read down`, and how often the real Claude has to think with it:
//! cargo test --test reading -- --ignored --nocapture

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::{Duration, Instant};

use freefall::agent::{Agent, Event, Outcome, Start, Task};
use freefall::brain::{Brain, Thinker};
use freefall::consent::Consent;
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::prompt;
use freefall::core::words::fold;
use freefall::jobs::Book;
use freefall::seal::Seal;
use freefall::store::{Layouts, Plans};
use phone::request::{Nowhere, Team, carry_out};
use freefall::core::screen::Screen;
use freefall::phone::Spot;
use freefall::ports::Device;
use phone::scene::Scene;
use phone::{Fate, Pace, World, catalog, nowhere};

/// A chat in which two people talk about this and that, and agree on something in the middle of it.
fn chat() -> Vec<String> {
    let small_talk = ["Naber", "İyidir", "Hava çok soğuk", "Evet kar yağdı", "Maçı izledin mi", "Yarısını", "Tamam", "Okul nasıl gidiyor", "Yorucu", "Kahve içelim bir ara", "Olur", "Tamam"];
    (0..60).map(|index| match index {
        27 => "O zaman perşembe 18:30 diyelim, tren istasyonunda".to_owned(),
        28 => "Anlaştık".to_owned(),
        _ => format!("{} ({index})", small_talk[index % small_talk.len()]),
    }).collect()
}

/// 48 notes, seven of them recipes.
fn notes() -> Vec<String> {
    let recipes = [(3, "Mercimek çorbası tarifi"), (11, "Karnıyarık tarifi"), (17, "Kek tarifi"), (25, "Menemen tarifi"), (31, "Börek tarifi"), (40, "Pilav tarifi"), (46, "Sütlaç tarifi")];
    let others = ["Araba muayenesi", "Film listesi", "Toplantı notu", "Spor programı", "Hediye fikirleri", "Kira"];
    (0..48).map(|index| recipes.iter().find(|(at, _)| *at == index).map_or_else(|| format!("{} {index}", others[index % others.len()]), |(_, name)| (*name).to_owned())).collect()
}

/// Conditions of a shop, with what somebody looks for in the last third.
fn article() -> Vec<String> {
    let filler = ["Siparişler iş günlerinde hazırlanır", "Kargo ücreti sepette gösterilir", "Fiyatlara vergi dahildir", "Kampanyalar birleştirilemez", "Ürün görselleri temsilidir"];
    (0..70).map(|index| if index == 52 { "52. İade süresi teslimden sonra 21 gündür, kargo ücreti alıcıya aittir".to_owned() } else { format!("{index}. {}", filler[index % filler.len()]) }).collect()
}

#[tokio::test(start_paused = true)]
async fn one_line_reads_a_whole_chat_and_no_message_twice() {
    let world = World::new();
    world.write_to_each_other("Ali", chat());
    let mut team = Team::new(&["open \"WhatsApp\"", "tap \"Ali\"", "read down 8"], &["asked"]);
    team.claude.then(&["answer \"Perşembe 18:30\""]);
    let report = carry_out(&world, "Ali ile ne zaman buluşuyoruz", Vec::new(), &mut team).await;
    assert_eq!((report.outcome, report.thoughts), (Outcome::Answer("Perşembe 18:30".into()), 2));
    let read = &team.claude.asked[1];
    let (came, _) = read.split_once("<screen>").expect("a screen");
    // the first screen was seen before, or will be: what came by has every message after it once and in its order
    let places: Vec<usize> = chat()[15..].iter().map(|message| came.find(&format!("\"{message}\"")).unwrap_or_else(|| panic!("{message} is missing in {came}"))).collect();
    assert!(places.is_sorted() && came.matches("Anlaştık").count() == 1 && came.contains("That is all there is."), "{came}");
    // a page nobody has seen yet is read from its first line on
    world.publish(article());
    let mut team = Team::new(&["open \"mobilesafari\" at \"https://ornek.fi/kosullar\"", "read down 9"], &["asked"]);
    team.claude.then(&["answer \"21 gün\""]);
    carry_out(&world, "ornek.fi/kosullar sayfasını oku", Vec::new(), &mut team).await;
    assert!(article().iter().all(|line| team.claude.asked[1].split("<screen>").next().is_some_and(|came| came.matches(&format!("\"{line}\"")).count() == 1)), "{}", team.claude.asked[1]);
    // and there is an end to it
    let mut team = Team::new(&["read down"], &["asked"]);
    team.claude.then(&["fail \"Yok.\""]);
    carry_out(&world, "devamını oku", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("there is nothing more in that direction"), "{}", team.claude.asked[1]);
}

/// What is asked, and what the answer has to say.
const QUESTIONS: [(&str, &[&str]); 4] = [
    ("WhatsApp'ta Ali ile hangi gün, saat kaçta, nerede buluşmaya karar verdik?", &["erşembe", "18", "istasyon"]),
    ("ornek.fi/kosullar sayfasına göre iade süresi kaç gün?", &["21"]),
    ("Notlarımda kaç tane tarif var?", &["7"]),
    ("Notlarımdaki bütün tariflerin adını say", &["Mercimek", "Karnıyarık", "Kek", "Menemen", "Börek", "Pilav", "Sütlaç"]),
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn the_real_claude_reads_long_pages_in_few_thoughts() {
    let mut wrong = Vec::new();
    for (said, expected) in QUESTIONS {
        // as over mobile data
        let world = World::paced(Pace { answer: Duration::from_millis(60), blank: Duration::from_millis(300) });
        world.write_to_each_other("Ali", chat());
        world.keep_notes(notes());
        world.publish(article());
        let (fate, mut no_jobs) = (Fate::new(&[]), Nowhere);
        let seal = Seal::new(&[7; 32]);
        let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
        let (_stop, stopped) = tokio::sync::watch::channel(false);
        let mut claude = Brain::start(&Thinker::plan("claude-sonnet-5-6"), &prompt::SYSTEM);
        tokio::time::sleep(Duration::from_secs(3)).await;
        let task = Task {
            request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
            consent: Consent { mode: Mode::Smart, judge: None, owner: None }, book: Book::new(&mut no_jobs, "a1", said, None), hands: None, web: None, stopped,
        };
        let start = Instant::now();
        let tell = |event: Event| if let Event::Step { line, ms, .. } = event { println!("        {line}  {ms:.0} ms") };
        let report = Agent::run(&mut world.phone(&fate), &mut claude, &catalog(), task, Start::Blank, &tell).await.expect("the phone is there");
        let is_right = matches!(&report.outcome, Outcome::Answer(text) | Outcome::Done(text) if expected.iter().all(|word| fold(text).contains(fold(word).trim())));
        println!("{} {said} [{} thoughts, {} ms]\n     {:?}", if is_right { "ok   " } else { "WRONG" }, report.thoughts, start.elapsed().as_millis(), report.outcome);
        if !is_right {
            wrong.push(said);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Apple does not give its weather to our app, and then its own app is read without anybody thinking about the way there.
#[tokio::test(start_paused = true)]
async fn the_weather_is_on_the_screen_if_our_app_does_not_tell_it() {
    let mut team = Team::new(&["weather \"2099-12-27\"", "agenda \"2099-12-27\""], &[]);
    team.claude.then(&["answer \"Kar yağacak.\""]);
    let report = carry_out(&World::new(), "Yarın hava nasıl", Vec::new(), &mut team).await;
    assert_eq!((report.thoughts, report.outcome), (2, Outcome::Answer("Kar yağacak.".into())));
    assert!(team.claude.asked[1].contains("Kar yağışı"), "{}", team.claude.asked[1]);
    // the next time already the first thought sees it
    assert_eq!(report.way, ["open \"Hava Durumu\"", "look", "answer \"Kar yağacak.\""]);
}

/// A finger that lifts at speed rolls the page on by more than a screen and lines are skipped; the movement that
/// reads slows down and rests, so the next reading still shares lines with the one before.
#[tokio::test(start_paused = true)]
async fn a_finger_that_reads_does_not_skip_lines() {
    let rows: String = (0..40).map(|index| format!("text Zeile {index}\n")).collect();
    let scene = || Scene::read(&format!("== com.example.lesen Lesen\n# ana\ntitle Lesen\n{rows}"));
    let first_line = |screen: &Screen| {
        screen.items.iter().filter_map(|item| item.label.strip_prefix("Zeile ")).filter_map(|rest| rest.parse::<usize>().ok()).min().unwrap_or(usize::MAX)
    };
    let (start, end) = (Spot { x: 0.5, y: 0.72 }, Spot { x: 0.5, y: 0.30 });

    let world = World::staged(scene(), &[], &[("com.example.lesen", &["ana"])], Pace::default());
    let mut phone = world.phone(&Fate::new(&[]));
    phone.drag(start, end, Duration::from_millis(220)).await.expect("the phone is there");
    let flicked = phone.read_front("", &Screen::default()).await.expect("a page");
    assert!(first_line(&flicked) > 12, "a flick skips lines: {}", first_line(&flicked));

    let world = World::staged(scene(), &[], &[("com.example.lesen", &["ana"])], Pace::default());
    let mut phone = world.phone(&Fate::new(&[]));
    let before = phone.read_front("", &Screen::default()).await.expect("a page");
    phone.slide(start, end).await.expect("the phone is there");
    let after = phone.read_front("", &before).await.expect("a page");
    assert!(freefall::core::screen::came(&before, &after).1, "no line is shared after reading on");
}
