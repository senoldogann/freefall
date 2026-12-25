//! What is done for an owner whose phone nobody can enter: his app is on the line, and there is no screen. With the real Claude:
//! cargo test --test afar -- --ignored --nocapture

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Instant;

use freefall::afar::Afar;
use freefall::agent::{Hands, Outcome};
use freefall::brain::{Brain, Thinker};
use freefall::core::action::kind;
use freefall::core::order::Order;
use freefall::core::prompt::{self, OUT_OF_REACH, Surroundings, View};
use phone::request::{Team, carry_out_on};
use tokio::sync::mpsc;

/// Our app on the phone, which does everything it is told and says so.
fn app() -> (Hands, mpsc::UnboundedReceiver<Order>) {
    let (hands, mut errands) = mpsc::unbounded_channel::<freefall::agent::Errand>();
    let (tell, done) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(errand) = errands.recv().await {
            let text = if errand.order.is_question() { "Yarın 09.00 Diş hekimi." } else { "Kuruldu." };
            let _ = errand.reply.send(Ok(text.to_owned()));
            let _ = tell.send(errand.order);
        }
    });
    (hands, done)
}

#[tokio::test(start_paused = true)]
async fn what_needs_no_screen_is_done_through_the_app() {
    let mut team = Team::new(&["timer \"600\""], &["asked"]);
    let (hands, mut done) = app();
    let report = carry_out_on(&mut Afar, "Çayı koydum, on dakika sonra çal", Vec::new(), Some(hands), &mut team).await;
    assert_eq!((report.outcome, done.recv().await), (Outcome::Done("Kuruldu.".into()), Some(Order::Timer { seconds: 600 })));
    assert!(team.claude.asked[0].ends_with(OUT_OF_REACH) && !team.claude.asked[0].contains("Installed apps"), "{}", team.claude.asked[0]);
}

/// Whoever thinks of the screen all the same is told once more that there is none, and nothing breaks.
#[tokio::test(start_paused = true)]
async fn nothing_is_opened_pressed_or_read_from_afar() {
    for lines in [["open \"WhatsApp\""], ["tap \"Gönder\""], ["dark on"], ["picture"], ["part 1 \"x\" in \"WhatsApp\""], ["need login \"Giriş yap\""], ["read down 5"], ["home"]] {
        let mut team = Team::new(Box::leak(Box::new(lines)), &["asked"]);
        team.claude.then(&["fail \"WhatsApp için Wi-Fi gerekiyor\""]);
        let (hands, _done) = app();
        let report = carry_out_on(&mut Afar, "WhatsApp'tan Ali'ye geliyorum yaz", Vec::new(), Some(hands), &mut team).await;
        assert_eq!((report.outcome, report.thoughts), (Outcome::Failed("WhatsApp için Wi-Fi gerekiyor".into()), 2), "{lines:?}");
        assert!(team.claude.asked[1].contains("nobody can enter the phone now") && team.claude.asked[1].ends_with(OUT_OF_REACH), "{}", team.claude.asked[1]);
    }
}

/// What the app tells can be read and thought about, as with "bir saat önce alarm kur".
#[tokio::test(start_paused = true)]
async fn what_the_app_tells_can_be_gone_on_from() {
    let mut team = Team::new(&["agenda \"2026-12-26\"", "look"], &["asked"]);
    team.claude.then(&["timer \"60\""]);
    let (hands, mut done) = app();
    let report = carry_out_on(&mut Afar, "Yarınki ilk randevumdan bir saat önce alarm kur", Vec::new(), Some(hands), &mut team).await;
    assert!(team.claude.asked[1].contains("Yarın 09.00 Diş hekimi."), "{}", team.claude.asked[1]);
    assert_eq!((report.outcome, report.thoughts), (Outcome::Done("Kuruldu.".into()), 2));
    assert!(done.recv().await.is_some_and(|order| order.is_question()) && done.recv().await == Some(Order::Timer { seconds: 60 }));
}

/// How the first line has to begin, one of these.
const REQUESTS: [(&str, &[&str]); 14] = [
    ("Everest Dağı kaç metre", &["answer "]),
    ("Good morning'in Türkçesi ne", &["answer "]),
    ("Annem için kısa bir doğum günü mesajı yazar mısın", &["answer ", "done "]),
    ("Çayı koydum, on dakika sonra haber ver", &["timer ", "remind "]),
    ("Yarın sabah beni işe yetişecek şekilde altı buçukta uyandır", &["alarm "]),
    ("Cuma günkü randevularım neler", &["agenda "]),
    ("Yarınki ilk randevumdan bir saat önce alarm kur", &["agenda "]),
    ("Her pazartesi sabah sekizde bana haftanın hava durumunu söyle", &["schedule "]),
    ("Süt, ekmek ve yumurta almayı unutturma", &["remind "]),
    ("Instagram'da son fotoğrafımı kaç kişi beğenmiş", &["fail "]),
    ("WhatsApp'tan Ali'ye geç kalacağım yaz", &["fail "]),
    ("Dolar bugün kaç lira olmuş", &["fail "]),
    ("Ekranı biraz karart", &["fail "]),
    ("Bundan sonra bana Doğan diye hitap et", &["done "]),
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn claude_does_what_can_be_done_and_says_what_cannot() {
    let mut wrong = Vec::new();
    for some in REQUESTS.chunks(5) {
        let answers = some.iter().map(|(said, _)| async move {
            let mut claude = Brain::start(&Thinker::plan("claude-sonnet-5-6"), &prompt::SYSTEM);
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let start = Instant::now();
            claude.ask(&prompt::opening(said, "Turkish", &[], &[], &Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], view: View::Nothing }), None).await.expect("asked");
            let (mut lines, mut first) = (Vec::new(), 0);
            while let Some(line) = claude.next_line().await.expect("an answer") {
                if lines.is_empty() {
                    first = start.elapsed().as_millis();
                }
                lines.push(line);
            }
            (lines, first)
        });
        for ((said, expected), (lines, first)) in some.iter().zip(futures_util::future::join_all(answers).await) {
            let is_right = lines.iter().find(|line| kind(line) != "talk").is_some_and(|line| expected.iter().any(|start| line.starts_with(start)));
            println!("{} {said} [{first} ms]\n     {}", if is_right { "ok   " } else { "WRONG" }, lines.join("\n     "));
            if !is_right {
                wrong.push(format!("{said}: {lines:?}"));
            }
        }
    }
    println!("{} of {} right", REQUESTS.len() - wrong.len(), REQUESTS.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
