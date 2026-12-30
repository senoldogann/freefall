//! What the real Claude makes of requests in English on an iPhone whose language is English:
//! cargo test --features live-eval,direct --test english -- --ignored --nocapture

use std::time::Instant;

use freefall::brain::{Brain, Thinker};
use freefall::core::action::kind;
use freefall::core::catalog::{App, Catalog};
use freefall::core::provider::SONNET;
use freefall::core::prompt::{self, Surroundings, View};
use freefall::language::Language;
use futures_util::StreamExt;

/// What he says, how the first line that does something begins, and what has to stand somewhere in the answer.
const CASES: [(&str, &str, &str); 21] = [
    ("Set an alarm for 7 tomorrow morning", "alarm \"2026-12-26 07:00\"", ""),
    ("Wake me an hour before nine on Monday", "alarm \"2026-12-28 08:00\"", ""),
    ("Remind me to buy milk at six", "remind ", "18:00"),
    ("What's the weather like in Boston tomorrow", "weather \"2026-12-26\" \"Boston\"", ""),
    ("Where's the nearest pharmacy", "near \"pharmacy\"", ""),
    ("Who won the match last night", "web ", ""),
    ("Turn on airplane mode", "switch \"Airplane Mode\" on", ""),
    ("My battery is dying, make the phone last longer", "switch \"Low Power Mode\" on", ""),
    ("How worn out is my battery", "page \"Battery Health\"", ""),
    ("Who called me", "page \"Recent Calls\"", "look"),
    ("My eyes hurt, make everything dark", "dark on", ""),
    ("Stop notifications from Instagram", "notifications \"Instagram\" off", ""),
    ("Text my mom on WhatsApp that I'm running late", "", "{Mom}"),
    ("Every morning at 8 tell me the weather", "schedule \"daily 08:00\"", ""),
    ("How long until my screen locks", "", "Auto-Lock"),
    ("Open the Duolingo page in the App Store", "find \"App Store\" \"Duolingo\"", "done"),
    ("Text Tom and Emma on WhatsApp what the weather will be in Oulu tomorrow", "part 1", "\"Tom\" \"Emma\""),
    ("What does \"serendipity\" mean", "answer ", ""),
    ("Remember that I park in P3", "done ", ""),
    ("What time is it", "answer ", "It"),
    ("Close everything except Spotify", "close all but \"Spotify\"", ""),
];

const HOME: &str = "app \"SpringBoard\"\n1 icon \"Phone\"\n2 icon \"Safari\"\n3 icon \"WhatsApp\"\n4 icon \"Calendar\"\n5 icon \"Notes\"\n6 icon \"Maps\"";

fn catalog() -> Catalog {
    let ids = ["AppStore", "DocumentsApp", "Health", "Maps", "MobileAddressBook", "MobileSMS", "Music", "Preferences", "calculator", "camera", "mobilecal", "mobilemail", "mobilenotes", "mobilephone", "mobilesafari", "mobileslideshow", "mobiletimer", "reminders", "weather"];
    let others = [("net.whatsapp.WhatsApp", "WhatsApp"), ("com.burbn.instagram", "Instagram"), ("com.spotify.client", "Spotify"), ("com.duolingo", "Duolingo")];
    let apple = ids.iter().map(|id| (format!("com.apple.{id}"), *id));
    Catalog::new(apple.chain(others.map(|(id, name)| (id.to_owned(), name))).map(|(bundle_id, name)| App { bundle_id, name: name.into(), schemes: Vec::new() }).collect())
}

async fn answer(said: &str) -> (Vec<String>, u128) {
    let catalog = catalog();
    let before = prompt::told(prompt::PLANS_KEPT);
    let facts = ["Müzik için Spotify kullanıyorsun.".to_owned(), "Annem dediğin kişi rehberde Mom diye kayıtlı.".to_owned()];
    let around = Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &facts, before: &before, maps: "", view: View::Screen(HOME) };
    let mut claude = Brain::start(&Thinker::plan(SONNET), prompt::system());
    let start = Instant::now();
    claude.ask(&prompt::opening(said, Language::now().name(), &catalog.names(), &catalog.links(), &around), None).await.expect("asked");
    let mut lines = Vec::new();
    while let Some(line) = claude.next_line().await.expect("an answer") {
        lines.push(line);
    }
    (lines, start.elapsed().as_millis())
}

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn requests_in_english_are_done_and_answered_in_english() {
    let ask = |(said, begins, holds): (&'static str, &'static str, &'static str)| Language::English.during(async move { (said, begins, holds, answer(said).await) });
    let told: Vec<_> = futures_util::stream::iter(CASES).map(ask).buffer_unordered(5).collect().await;
    let mut wrong = 0;
    for (said, begins, holds, (lines, ms)) in &told {
        let is_begun = lines.iter().find(|line| kind(line) != "talk").is_some_and(|line| line.starts_with(begins));
        let text = lines.join("\n     ");
        let is_right = is_begun && text.contains(holds) && !text.contains(|letter| "çğışÇĞİŞ".contains(letter));
        wrong += usize::from(!is_right);
        println!("{} {said} [{ms} ms]\n     {text}", if is_right { "ok   " } else { "WRONG" });
    }
    println!("{} of {} right", told.len() - wrong, told.len());
    assert_eq!(wrong, 0);
}
