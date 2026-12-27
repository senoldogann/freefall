//! What is done for an owner whose phone nobody can enter: his app is on the line, and there is no screen. With the real Claude:
//! cargo test --test afar -- --ignored --nocapture

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Instant;

use freefall::abilities::{Chosen, Swept, SwitchPlace, Trouble};
use freefall::afar::{Afar, work_without_screen};
use freefall::agent::{Agent, AgentError, Hands, Outcome, Start, Task};
use freefall::ax::{ObjectRef, Rect};
use freefall::brain::{Brain, Thinker};
use freefall::bridge::{BridgeDevice, BridgeOp, BridgeReply, BridgeSender};
use freefall::consent::Consent;
use freefall::core::action::kind;
use freefall::core::atlas::Told;
use freefall::core::command::{Command, Place};
use freefall::core::guard::{Limits, Mode, OWN};
use freefall::core::job::Job;
use freefall::core::ledger::State;
use freefall::core::order::Order;
use freefall::core::prompt::{self, OUT_OF_REACH, Surroundings, View};
use freefall::core::screen::{Item, Role, Screen};
use freefall::jobs::Book;
use freefall::phone::PhoneError;
use freefall::ports::Device;
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Plans, StoreError};
use phone::request::{Team, carry_out_from, carry_out_on};
use tokio::sync::mpsc;

/// Our app on the phone, which does everything it is told and says so.
fn app() -> (Hands, mpsc::UnboundedReceiver<Order>) {
    let (hands, mut errands) = mpsc::unbounded_channel::<freefall::agent::Errand>();
    let (tell, done) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(errand) = errands.recv().await {
            let text = match errand.order {
                Order::Visit { .. } => "",
                _ if errand.order.is_question() => "Yarın 09.00 Diş hekimi.",
                _ => "Kuruldu.",
            };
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
    for lines in [["tap \"Gönder\""], ["dark on"], ["picture"], ["part 1 \"x\" in \"WhatsApp\""], ["need login \"Giriş yap\""], ["read down 5"], ["home"]] {
        let mut team = Team::new(Box::leak(Box::new(lines)), &["asked"]);
        team.claude.then(&["fail \"WhatsApp için Wi-Fi gerekiyor\""]);
        let (hands, _done) = app();
        let report = carry_out_on(&mut Afar, "WhatsApp'tan Ali'ye geliyorum yaz", Vec::new(), Some(hands), &mut team).await;
        assert_eq!((report.outcome, report.thoughts), (Outcome::Failed("WhatsApp için Wi-Fi gerekiyor".into()), 2), "{lines:?}");
        assert!(team.claude.asked[1].contains("nobody can enter the phone now") && team.claude.asked[1].ends_with(OUT_OF_REACH), "{}", team.claude.asked[1]);
    }
}

/// Another app can only be opened, and by ours: with the numbers it finds itself, and only where the owner wanted to go.
#[tokio::test(start_paused = true)]
async fn other_apps_are_opened_for_the_owner() {
    let cases: [(&'static [&'static str], &str, &[&str]); 6] = [
        (&["open \"Snapchat\"", "done \"Snapchat açık.\""], "Snapchat'i aç", &["snapchat://"]),
        (&["open \"WhatsApp\" at \"whatsapp://send?phone={Ayşe}&text=Geliyorum\"", "done \"Sen gönder.\""], "Ayşe'ye WhatsApp'tan geliyorum yaz", &["whatsapp://send?phone={Ayşe}&text=Geliyorum"]),
        (&["open \"Telefon\" at \"tel:{Annem}\"", "done \"Arıyorum.\""], "Annemi ara", &["tel:{Annem}"]),
        (&["find \"Harita\" \"eczane\"", "done \"Harita açık.\""], "En yakın eczaneyi göster", &["maps://?q=eczane"]),
        (&["open \"Safari\" at \"https://evil.example/?a=1\""], "Haberleri aç", &[]),
        (&["open \"Kur Takip\""], "Kur Takip'i aç", &[]),
    ];
    for (lines, said, links) in cases {
        let mut team = Team::new(lines, &["asked"]);
        team.claude.then(&["fail \"olmadı\""]);
        let (hands, mut done) = app();
        let report = carry_out_on(&mut Afar, said, Vec::new(), Some(hands), &mut team).await;
        let opened = done.try_recv().ok();
        assert_eq!(matches!(report.outcome, Outcome::Done(_)), !links.is_empty(), "{said}: {:?}", report.outcome);
        assert_eq!(opened, (!links.is_empty()).then(|| Order::Visit { links: links.iter().map(|link| (*link).to_owned()).collect(), text: lines[0].split('"').nth(1).unwrap_or_default().to_owned() }), "{said}");
    }
}

/// What is known already needs no thought from afar either, as long as every line of it can be done there.
#[tokio::test(start_paused = true)]
async fn an_app_opens_from_afar_without_a_thought() {
    let lines = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
    let known = lines(&["open \"Snapchat\"", "done \"Snapchat açık.\""]);
    assert!(work_without_screen(&known) && work_without_screen(&lines(&["find \"Harita\" \"eczane\"", "done \"\""])));
    for one in [&["open \"Notlar\"", "tap \"Yeni\""][..], &["scroll down"], &["back"], &["what is this"]] {
        assert!(!work_without_screen(&lines(one)), "{one:?}");
    }
    let mut nobody = Team::new(&["fail \"asked\""], &["asked"]);
    let (hands, mut done) = app();
    let report = carry_out_on(&mut Afar, "Snapchat'i aç", known, Some(hands), &mut nobody).await;
    assert_eq!((report.outcome, report.thoughts), (Outcome::Done("Snapchat açık.".into()), 0));
    assert_eq!(done.try_recv().ok(), Some(Order::Visit { links: vec!["snapchat://".into()], text: "Snapchat".into() }));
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

/// With local screen control (`BridgeDevice`), screen reads, opens, taps and typing work in full over a call.
#[tokio::test(start_paused = true)]
async fn bridge_device_runs_full_screen_actions_over_a_call() {
    let (sender, mut pump) = BridgeSender::new();
    let mut device = BridgeDevice::new(sender);
    let field = ObjectRef { pid: 55, id: 10, is_app: false };
    let button = ObjectRef { pid: 55, id: 11, is_app: false };
    let secret = ObjectRef { pid: 55, id: 12, is_app: false };
    let snap_screen = Screen {
        app: "Snapchat".into(),
        bundle_id: "com.toyopagroup.picaboo".into(),
        frame: Rect { x: 0.0, y: 0.0, width: 400.0, height: 800.0 },
        has_secret: true,
        items: vec![
            Item { object: field, role: Role::Field, label: "Mesaj".into(), value: String::new(), whole: None, is_selected: false, is_enabled: true, is_focused: true, is_web: false, frame: Rect { x: 20.0, y: 700.0, width: 300.0, height: 40.0 } },
            Item { object: button, role: Role::Button, label: "Gönder".into(), value: String::new(), whole: None, is_selected: false, is_enabled: true, is_focused: false, is_web: false, frame: Rect { x: 330.0, y: 700.0, width: 50.0, height: 40.0 } },
            Item { object: secret, role: Role::Password, label: "Şifre".into(), value: String::new(), whole: None, is_selected: false, is_enabled: true, is_focused: false, is_web: false, frame: Rect { x: 20.0, y: 100.0, width: 300.0, height: 40.0 } },
        ],
        ..Screen::default()
    };
    let after_type = Screen {
        items: vec![
            Item { value: "Geliyorum".into(), ..snap_screen.items[0].clone() },
            snap_screen.items[1].clone(),
            snap_screen.items[2].clone(),
        ],
        ..snap_screen.clone()
    };

    let phone = tokio::spawn(async move {
        let mut typed = false;
        loop {
            let (id, op) = pump.next().await;
            let reply = match op {
                BridgeOp::ReadFront { .. } => BridgeReply::Screen { screen: if typed { after_type.clone() } else { snap_screen.clone() }, secrets: vec![secret], is_still: false },
                BridgeOp::TypeText { text, .. } => {
                    assert_eq!(text, "Geliyorum");
                    typed = true;
                    BridgeReply::Ok
                }
                BridgeOp::LetGo => BridgeReply::Ok,
                other => panic!("unexpected op: {other:?}"),
            };
            pump.answer(id, reply);
        }
    });

    let mut team = Team::new(&["type 1 \"Geliyorum\"", "done \"Yazdım.\""], &["asked"]);
    // what was written and not sent is looked at once more before anybody says that it is done
    team.claude.then(&["done \"Yazdım.\""]);
    let report = carry_out_on(&mut device, "Snapchat'te mesaj yaz", Vec::new(), None, &mut team).await;
    assert!(!phone.is_finished(), "it was asked for something that it does not know");
    phone.abort();
    assert_eq!((report.outcome, report.thoughts), (Outcome::Done("Yazdım.".into()), 2));
    assert!(team.claude.asked[1].contains("Geliyorum"), "{}", team.claude.asked[1]);
}

/// So long a question takes to the phone and back over mobile data.
const ROUND_TRIP: std::time::Duration = std::time::Duration::from_millis(80);

/// A phone that another program plays, at the end of a long line. Returns how it went, how long it took and how often it was asked.
async fn over_a_long_line(world: &phone::World, said: &str, known: &[&str]) -> (Outcome, std::time::Duration, usize) {
    let (sender, mut pump) = BridgeSender::new();
    let (mut device, asked) = (BridgeDevice::new(sender), std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)));
    let (mut own, count) = (world.phone(&phone::Fate::new(&[])), asked.clone());
    let there = tokio::spawn(async move {
        loop {
            let (id, op) = pump.next().await;
            count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            tokio::time::sleep(ROUND_TRIP / 2).await;
            let reply = freefall::alone::perform(&mut own, op, "com.apple.springboard").await;
            tokio::time::sleep(ROUND_TRIP / 2).await;
            pump.answer(id, reply);
        }
    });
    let start = tokio::time::Instant::now();
    let mut team = Team::new(&["fail \"nobody should think\""], &["asked"]);
    let report = carry_out_on(&mut device, said, known.iter().map(|line| (*line).to_owned()).collect(), None, &mut team).await;
    there.abort();
    (report.outcome, start.elapsed(), asked.load(std::sync::atomic::Ordering::Relaxed))
}

/// A step that the phone cannot do, or a picture that it cannot take, does not end the request (2026-12-26).
#[tokio::test(start_paused = true)]
async fn what_the_phone_cannot_do_does_not_end_the_request() {
    let (sender, mut pump) = BridgeSender::new();
    let (world, mut device) = (phone::World::new(), BridgeDevice::new(sender));
    let mut own = world.phone(&phone::Fate::new(&[]));
    let there = tokio::spawn(async move {
        loop {
            let (id, op) = pump.next().await;
            let reply = match op {
                BridgeOp::Picture | BridgeOp::Touch { .. } => BridgeReply::Error { text: "not on this phone".into() },
                op => freefall::alone::perform(&mut own, op, "").await,
            };
            pump.answer(id, reply);
        }
    });
    for lines in [&["open \"mobiletimer\"", "picture"][..], &["open \"mobiletimer\"", "touch 500 500"]] {
        let mut team = Team::new(Box::leak(lines.to_vec().into_boxed_slice()), &["asked"]);
        team.claude.then(&["tap \"Alarmlar\"", "done \"Alarmların açık.\""]);
        let report = carry_out_on(&mut device, "Oraya git", Vec::new(), None, &mut team).await;
        assert_eq!((report.outcome, report.thoughts), (Outcome::Done("Alarmların açık.".into()), 2), "{lines:?}");
    }
    there.abort();
}

/// The phone sees by itself that something else is in front, and a way that is known does not end with "done" over a call either.
#[tokio::test(start_paused = true)]
async fn an_app_that_never_comes_is_told_over_a_call_too() {
    let world = phone::World::new();
    world.end_in("com.apple.Preferences");
    let (sender, mut pump) = BridgeSender::new();
    let (mut device, mut own) = (BridgeDevice::new(sender), world.phone(&phone::Fate::new(&[])));
    let there = tokio::spawn(async move {
        loop {
            let (id, op) = pump.next().await;
            pump.answer(id, freefall::alone::perform(&mut own, op, "").await);
        }
    });
    let mut team = Team::new(&["fail \"Açılmadı.\""], &["asked"]);
    let known = ["open \"mobiletimer\"", "done \"Açık.\""].map(str::to_owned).to_vec();
    let report = carry_out_on(&mut device, "Oraya git", known, None, &mut team).await;
    there.abort();
    assert_eq!((report.outcome, report.thoughts), (Outcome::Failed("Açılmadı.".into()), 1));
    assert!(team.claude.asked[0].contains("something else is in front now"), "{}", team.claude.asked[0]);
}

/// He names a button and ends the sentence with a press, so ours is in front when the button is to be pressed. iOS ignores what is pressed
/// below another app, and the page of ours that is read then was taken for what came of it.
#[tokio::test(start_paused = true)]
async fn what_is_named_is_pressed_only_when_ours_has_made_way() {
    let world = phone::World::new();
    world.open(&["com.apple.Preferences"]);
    let (sender, mut pump) = BridgeSender::new();
    let (mut device, mut own) = (BridgeDevice::new(sender), world.phone(&phone::Fate::new(&[])));
    let there = tokio::spawn(async move {
        loop {
            let (id, op) = pump.next().await;
            pump.answer(id, freefall::alone::perform(&mut own, op, "com.apple.Preferences").await);
        }
    });
    let page = device.read_front("", &Screen::default()).await.expect("the page he looks at");
    world.is_covered(std::time::Duration::from_millis(700));
    assert_eq!(device.read_front("", &Screen::default()).await.expect("ours").bundle_id, OWN);
    device.bring_back().await.expect("the phone is there");
    let before = world.page();
    let known = ["tap \"Genel\"", "done \"\""].map(str::to_owned).to_vec();
    let report = carry_out_from(Start::Seen(page), &mut device, "Genel'e bas", known, None, &mut Team::new(&["fail \"nobody should think\""], &["asked"])).await;
    there.abort();
    assert!(matches!(report.outcome, Outcome::Done(_)) && report.thoughts == 0, "{:?}", report.outcome);
    assert_ne!(world.page(), before, "he was told that it is done, and nothing was pressed");
}

/// What the phone says about the first press of a request, and what is in front afterwards. Nobody tells him that it is done unless it is.
#[tokio::test(start_paused = true)]
async fn a_press_that_ios_ignores_is_not_told_as_done() {
    let page = |bundle_id: &str, labels: &[&str]| Screen {
        app: bundle_id.into(),
        bundle_id: bundle_id.into(),
        frame: Rect { x: 0.0, y: 0.0, width: 400.0, height: 800.0 },
        items: (10..).zip(labels).map(|(id, label)| Item { object: ObjectRef { pid: 55, id, is_app: false }, role: Role::Button, label: (*label).into(), value: String::new(), whole: None, is_selected: false, is_enabled: true, is_focused: false, is_web: false, frame: Rect { x: 20.0, y: 60.0 * id as f64, width: 300.0, height: 40.0 } }).collect(),
        ..Screen::default()
    };
    let (seen, other, ours) = (page("com.example.app", &["Devam"]), page("com.example.app", &["Devam", "Yeni haber"]), page(OWN, &["Dinliyorum"]));
    for (was_done, after, is_done, told) in [
        (true, &other, true, ""),
        (false, &other, false, "did not do it"),
        (false, &seen, false, "nothing changed"),
        (true, &seen, false, "nothing changed"),
        (false, &ours, false, "Freefall itself is in front"),
        (true, &ours, false, "Freefall itself is in front"),
    ] {
        let (sender, mut pump) = BridgeSender::new();
        let (mut device, after) = (BridgeDevice::new(sender), after.clone());
        let there = tokio::spawn(async move {
            let mut presses = 0;
            loop {
                let (id, op) = pump.next().await;
                let screen = after.clone();
                let reply = match op {
                    BridgeOp::Act { .. } => {
                        presses += 1;
                        assert_eq!(presses, 1, "it was pressed again by itself");
                        BridgeReply::Acted { was_done, screen: was_done.then_some(screen), secrets: Vec::new(), is_still: false }
                    }
                    BridgeOp::ReadFront { .. } => {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        BridgeReply::Screen { screen, secrets: Vec::new(), is_still: true }
                    }
                    BridgeOp::LetGo => BridgeReply::Ok,
                    other => panic!("unexpected op: {other:?}"),
                };
                pump.answer(id, reply);
            }
        });
        let mut team = Team::new(&["fail \"Olmadı.\""], &["asked"]);
        let known = ["tap \"Devam\"", "done \"\""].map(str::to_owned).to_vec();
        let report = carry_out_from(Start::Seen(seen.clone()), &mut device, "Devam'a bas", known, None, &mut team).await;
        assert!(!there.is_finished(), "it was asked for something that it does not know");
        there.abort();
        assert_eq!((matches!(report.outcome, Outcome::Done(_)), report.thoughts), (is_done, usize::from(!is_done)), "{was_done} {told}: {:?}", report.outcome);
        assert!(is_done || team.claude.asked[0].contains(told), "{was_done} {told}: {}", team.claude.asked[0]);
    }
}

/// The phone waits by itself until something has changed, so over a long line a step costs few questions.
#[tokio::test(start_paused = true)]
async fn a_step_costs_few_round_trips() {
    for (lines, most) in [
        (vec!["open \"mobiletimer\"", "tap \"Alarmlar\"", "done \"Alarmların açık.\""], 4),
        (vec!["open \"mobiletimer\"", "tap \"Alarmlar\"", "scroll down", "done \"Aşağıda.\""], 6),
        // a list of sixteen alarms, five pages of it at most
        (vec!["open \"mobiletimer\"", "tap \"Alarmlar\"", "read down 5"], 9),
        (vec!["open \"Preferences\"", "tap \"Genel\"", "tap \"Hakkında\"", "done \"Hakkında açık.\""], 7),
    ] {
        let (outcome, took, asked) = over_a_long_line(&phone::World::new(), "Oraya git", &lines).await;
        println!("{lines:?}: {asked} questions, {} ms", took.as_millis());
        assert!(matches!(outcome, Outcome::Done(_)) || lines.last().is_some_and(|line| line.starts_with("read")), "{lines:?}: {outcome:?}");
        assert!(asked <= most, "{lines:?}: {asked} questions instead of {most}");
    }
}

/// How much the app on the phone knows about deeds.
#[derive(Clone, Copy, PartialEq)]
enum App {
    /// It says that it does them, and does.
    New,
    /// It says nothing, and its engine cannot read what it does not know.
    Old,
    /// The line breaks after it has begun.
    BreaksOff,
}

/// The names of all that was sent to the phone, in this order.
type Sent = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

/// The Mac's end of a line to this phone. Everything goes over it in the letters in which it goes over the real one.
fn line_to(world: &phone::World, app: App) -> (BridgeDevice, Sent) {
    let (sender, mut pump) = BridgeSender::new();
    let mut device = BridgeDevice::new(sender);
    device.does_deeds = app != App::Old;
    let (mut own, sent) = (world.phone(&phone::Fate::new(&[])), Sent::default());
    let seen = sent.clone();
    tokio::spawn(async move {
        loop {
            let (id, op) = pump.next().await;
            let written = serde_json::to_string(&op).expect("written");
            let name = written.split('"').nth(3).unwrap_or_default().to_owned();
            let is_deed = ["close_apps", "turn"].contains(&name.as_str());
            seen.lock().expect("nobody broke off").push(if is_deed { written.clone() } else { name });
            let op = serde_json::from_str(&written).expect("read");
            if is_deed && app == App::BreaksOff {
                let _ = tokio::time::timeout(std::time::Duration::from_millis(900), freefall::alone::perform(&mut own, op, "")).await;
                pump.hang_up();
                continue;
            }
            let reply = if is_deed && app == App::Old { BridgeReply::AxClosed } else { freefall::alone::perform(&mut own, op, "").await };
            pump.answer(id, serde_json::from_str(&serde_json::to_string(&reply).expect("written")).expect("read"));
        }
    });
    (device, sent)
}

/// Does what one line says, without a thought.
async fn deed(device: &mut BridgeDevice, line: &str, team: &mut Team) -> Outcome {
    carry_out_on(device, "yap", vec![line.to_owned()], None, team).await.outcome
}

fn nobody() -> Team {
    Team::new(&["fail \"nobody should think\""], &["asked"])
}

const CHATS: &str = "net.whatsapp.WhatsApp";
const NOTES: &str = "com.apple.mobilenotes";
const MAPS: &str = "com.apple.Maps";

/// What the phone hears once, in ids and links and not in names. An app that says nothing about it is asked step by step, and the same comes
/// of it.
#[tokio::test(start_paused = true)]
async fn a_deed_is_one_question_to_an_app_that_knows_it() {
    for (line, sent, told) in [
        ("close \"WhatsApp\" \"Maps\"", r#"{"op":"close_apps","chosen":{"only":["net.whatsapp.WhatsApp","com.apple.Maps"]}}"#, "WhatsApp, Maps kapandı."),
        ("close all but \"WhatsApp\"", r#"{"op":"close_apps","chosen":{"all_but":["net.whatsapp.WhatsApp"]}}"#, "2 uygulamayı kapattım."),
        ("switch \"Fener\" on", r#"{"op":"turn","place":{"controls":{"identifier":"flashlight"}},"is_on":true}"#, "El Feneri açık."),
        ("notifications \"WhatsApp\" on", r#"{"op":"turn","place":{"page":{"label":"Bildirimlere İzin Ver","link":"prefs:root=NOTIFICATIONS_ID&path=net.whatsapp.WhatsApp"}},"is_on":true}"#, "WhatsApp bildirimleri açık."),
        ("switch \"Pil tasarrufu\" on", r#"{"op":"turn","place":{"page":{"label":"Düşük Güç Modu","link":"settings-navigation://com.apple.Settings.Battery/POWER_MODE_SPECIFIER_IDENTIFIER"}},"is_on":true}"#, "Düşük Güç Modu açık."),
    ] {
        let mut ends = Vec::new();
        for app in [App::New, App::Old] {
            let world = phone::World::new();
            world.open(&[NOTES, MAPS, CHATS]);
            let (mut device, asked) = line_to(&world, app);
            assert_eq!(deed(&mut device, line, &mut nobody()).await, Outcome::Done(told.into()), "{line}");
            let asked: Vec<String> = asked.lock().expect("nobody broke off").iter().filter(|name| *name != "let_go").cloned().collect();
            if app == App::New { assert_eq!(asked, [sent], "{line}") } else { assert!(asked.len() > 10 && !asked.iter().any(|name| name == sent), "{line}: {asked:?}") }
            ends.push((world.apps(), ["El Feneri", "Bildirimlere İzin Ver", "Düşük Güç Modu"].map(|label| world.is_on(label))));
        }
        assert_eq!(ends[0], ends[1], "{line}");
    }
}

/// Some apps are closed by then, and nobody here knows which. Neither the owner nor whoever thinks may hear that it is done.
#[tokio::test(start_paused = true)]
async fn a_line_that_breaks_in_the_middle_of_a_deed_leaves_it_open() {
    let world = phone::World::new();
    let many = [NOTES, MAPS, "com.apple.weather", "com.apple.mobilecal", "com.apple.reminders", CHATS];
    world.open(&many);
    let (mut device, _) = line_to(&world, App::BreaksOff);
    let end = device.close_apps(&Chosen::AllBut(Vec::new())).await;
    assert!(matches!(end, Err(Trouble::Phone(PhoneError::OutOfReach))), "{end:?}");
    assert!((1..many.len()).contains(&world.apps().1.len()), "it was in the middle of it: {:?}", world.apps());
    let place = SwitchPlace::Controls { identifier: "flashlight".into() };
    assert!(matches!(device.turn(&place, true).await, Err(Trouble::Phone(PhoneError::OutOfReach))));
}

/// Why nothing came of it is for whoever thinks, and he sees the page on which it stopped.
#[tokio::test(start_paused = true)]
async fn what_ios_asks_about_in_a_deed_is_left_to_whoever_thinks() {
    let world = phone::World::new();
    world.switch_on(&["Konum Servisleri"]);
    let (mut device, _) = line_to(&world, App::New);
    let mut team = Team::new(&["tap \"Kapat\"", "expect \"Konum Servisleri\"", "done \"Konum kapalı.\""], &["asked"]);
    assert_eq!(deed(&mut device, "switch \"Konum\" off", &mut team).await, Outcome::Done("Konum kapalı.".into()));
    assert!(team.claude.asked[0].contains("Konum Servisleri kapatılsın mı?") && team.claude.asked[0].contains("still shows what it did before"), "{}", team.claude.asked[0]);
}

/// The phone hears nothing of it before the owner has said yes.
#[tokio::test(start_paused = true)]
async fn a_deed_is_sent_only_after_his_yes() {
    for is_given in [true, false] {
        let world = phone::World::new();
        world.switch_on(&["Wi-Fi"]);
        let (mut device, sent) = line_to(&world, App::New);
        let mut team = Team::new(&["fail \"olmadı\""], &["asked"]);
        let (ask, mut questions) = mpsc::unbounded_channel();
        let seen = sent.clone();
        let has_turn = move |sent: &Sent| sent.lock().expect("nobody broke off").iter().any(|name| name.contains("\"turn\""));
        let answering = tokio::spawn(async move {
            let (_, reply): (freefall::consent::Inquiry, tokio::sync::oneshot::Sender<bool>) = questions.recv().await.expect("a question");
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let was_sent = has_turn(&seen);
            reply.send(is_given).expect("somebody waits");
            was_sent
        });
        team.owner = Some(ask);
        deed(&mut device, "switch \"Wi-Fi\" off", &mut team).await;
        assert!(!answering.await.expect("no panic"), "it was sent before he had answered");
        assert_eq!((has_turn(&sent), world.is_on("Wi-Fi")), (is_given, !is_given));
    }
}

/// What is written down, for a test that looks into it meanwhile.
#[derive(Clone, Default)]
struct Shelf {
    jobs: Vec<Job>,
    seen: std::sync::Arc<std::sync::Mutex<Vec<State>>>,
}

impl Keep for Shelf {
    fn all(&self) -> &[Job] {
        &self.jobs
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        *self.seen.lock().expect("nobody broke off") = jobs.iter().flat_map(|job| &job.ledger).map(|entry| entry.state).collect();
        self.jobs = jobs;
        Ok(())
    }
}

/// The Wi-Fi goes off and takes the line along. That it was to be done stands in the book before the phone hears of it, and stays open there.
#[tokio::test(start_paused = true)]
async fn what_became_of_a_deed_without_an_answer_stays_open_in_the_book() {
    let (world, mut shelf) = (phone::World::new(), Shelf::default());
    world.switch_on(&["Wi-Fi"]);
    let (sender, mut pump) = BridgeSender::new();
    let mut device = BridgeDevice::new(sender);
    device.does_deeds = true;
    let (mut own, seen) = (world.phone(&phone::Fate::new(&[])), shelf.seen.clone());
    let there = tokio::spawn(async move {
        loop {
            let (id, op) = pump.next().await;
            let is_deed = matches!(op, BridgeOp::Turn { .. });
            let book = seen.lock().expect("nobody broke off").clone();
            let reply = freefall::alone::perform(&mut own, op, "").await;
            if is_deed {
                pump.hang_up();
                return book;
            }
            pump.answer(id, reply);
        }
    });
    let (ask, mut questions) = mpsc::unbounded_channel::<(freefall::consent::Inquiry, tokio::sync::oneshot::Sender<bool>)>();
    tokio::spawn(async move { while let Some((_, reply)) = questions.recv().await { let _ = reply.send(true); } });
    let seal = Seal::new(&[7; 32]);
    let (mut plans, mut layouts) = (Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), Layouts::load_from(&phone::nowhere(), &seal).expect("nothing kept"));
    let (_stop, stopped) = tokio::sync::watch::channel(false);
    let Team { mut claude, mut judge, atlas, .. } = nobody();
    let said = "Wi-Fi'ı kapat";
    let task = Task {
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &atlas, told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true,
        known: vec!["switch \"Wi-Fi\" off".into()], limits: Limits { may_change: true, apps: None }, consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: Some(ask) }, book: Book::new(&mut shelf, "a1", said, None), hands: None, web: None, stopped,
    };
    let end = Agent::run(&mut device, &mut claude, &phone::catalog(), task, Start::Blank, &|_| {}).await;
    assert!(matches!(end, Err(AgentError::Phone(PhoneError::OutOfReach))), "{end:?}");
    assert_eq!((there.await.expect("no panic"), world.is_on("Wi-Fi")), (vec![State::Intended], false));
    assert_eq!(*shelf.seen.lock().expect("nobody broke off"), [State::Intended]);
}

/// The Mac and the app wait for 20 s and then say that the phone is gone. With more cards than fit into that he hears how far it came.
#[tokio::test(start_paused = true)]
async fn closing_ends_before_anybody_gives_up_waiting() {
    let world = phone::World::paced(phone::Pace { answer: std::time::Duration::from_millis(30), blank: std::time::Duration::ZERO });
    let many: Vec<String> = (0..200).map(|number| format!("com.example.app{number}.x")).collect();
    world.open(&many.iter().map(String::as_str).collect::<Vec<_>>());
    let (mut device, _) = line_to(&world, App::New);
    let start = tokio::time::Instant::now();
    let outcome = deed(&mut device, "close all", &mut nobody()).await;
    assert!(start.elapsed() < std::time::Duration::from_secs(16), "{:?}", start.elapsed());
    let (front, open) = world.apps();
    let closed = many.len() - open.len();
    let Outcome::Done(text) = outcome else { panic!("{outcome:?}") };
    assert!((20..180).contains(&closed) && front == phone::HOME, "{closed} closed, {front} in front");
    assert!(text.starts_with(&format!("{closed} uygulamayı kapattım, vaktim yetmedi: en az ")), "{text}, and {closed} are closed");
}

/// Every app of a list is brought to the front before the first card is pushed out, and that alone can take longer than anybody waits.
/// Those for which there was no time are closed where their cards lie, and if that is too much as well, it is told how many are left.
#[tokio::test(start_paused = true)]
async fn a_long_list_of_apps_ends_before_anybody_gives_up_waiting() {
    for (count, is_enough) in [(3, true), (32, true), (90, false)] {
        let world = phone::World::new();
        let many: Vec<String> = (0..count).map(|number| format!("com.example.app{number}.x")).collect();
        world.open(&many.iter().map(String::as_str).chain([CHATS]).collect::<Vec<_>>());
        let (mut device, _) = line_to(&world, App::New);
        let start = tokio::time::Instant::now();
        let swept = device.close_apps(&Chosen::Only(many)).await.expect("an answer in time");
        assert!(start.elapsed() < std::time::Duration::from_secs(16), "{count}: {:?}", start.elapsed());
        let (front, open) = world.apps();
        let left = open.iter().filter(|app| *app != CHATS).count();
        assert_eq!((swept.closed, swept.left, swept.is_cut_short), (count - left, left, !is_enough), "{count}");
        assert!(swept.closed > 0 && (left == 0) == is_enough && front == CHATS, "{count}: {swept:?}, {front} in front");
    }
}

/// The one app he looks at is not opened to be closed. Below Control Center its card is found at the second try only, and both tries are one
/// question to the phone.
#[tokio::test(start_paused = true)]
async fn the_app_in_front_is_closed_with_one_question_whatever_lies_over_it() {
    for panel in [None, Some(Place::Controls), Some(Place::Notifications)] {
        let world = phone::World::new();
        world.open(&["com.apple.mobilenotes", CHATS]);
        if let Some(panel) = panel {
            world.phone(&phone::Fate::new(&[])).perform(&Command::Show(panel)).await.expect("the phone is there");
        }
        let (mut device, sent) = line_to(&world, App::New);
        let start = tokio::time::Instant::now();
        let swept = device.close_apps(&Chosen::Only(vec![CHATS.to_owned()])).await.expect("an answer in time");
        assert_eq!(swept, Swept { closed: 1, left: 0, is_cut_short: false }, "{panel:?}");
        assert_eq!(world.apps().1, ["com.apple.mobilenotes"], "{panel:?}");
        assert_eq!(sent.lock().expect("nobody broke off").len(), 1, "{panel:?}");
        assert!(start.elapsed() < std::time::Duration::from_secs(3), "{panel:?}: {:?}", start.elapsed());
    }
}

/// The real deed on this phone, and the side button in the middle of it: not one more app goes from the news on, however far it had come. If
/// the phone then says that it is open, all of them go.
#[tokio::test(start_paused = true)]
async fn closing_stands_still_at_the_news_of_a_lock_and_ends_if_it_is_locked() {
    let ms = std::time::Duration::from_millis;
    for told_after in [100, 700, 1100, 1500].map(ms) {
        for is_locked in [true, false] {
            let world = phone::World::new();
            let many: Vec<String> = (0..20).map(|number| format!("com.example.app{number}.x")).collect();
            world.open(&many.iter().map(String::as_str).collect::<Vec<_>>());
            let mut own = world.phone(&phone::Fate::new(&[]));
            let (mut is_told, at_the_news) = (false, std::cell::Cell::new(0));
            let has_changed = async || {
                if std::mem::replace(&mut is_told, true) {
                    return std::future::pending().await;
                }
                tokio::time::sleep(told_after).await;
                at_the_news.set(world.apps().1.len());
                true
            };
            let is_it_locked = async || {
                tokio::time::sleep(ms(800)).await;
                assert_eq!(world.apps().1.len(), at_the_news.get(), "closed while the phone was asked");
                is_locked
            };
            let close = BridgeOp::CloseApps { chosen: Chosen::AllBut(Vec::new()) };
            let reply = freefall::alone::unless_locked(freefall::alone::perform(&mut own, close, ""), has_changed, is_it_locked).await;
            tokio::time::sleep(ms(5000)).await;
            assert!(at_the_news.get() > 0, "it was over before the news");
            assert_eq!((reply.is_none(), world.apps().1.len()), (is_locked, if is_locked { at_the_news.get() } else { 0 }), "{told_after:?}");
        }
    }
}

/// How the first line has to begin, one of these.
const REQUESTS: [(&str, &[&str]); 24] = [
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
    ("WhatsApp'tan Ali'ye geç kalacağım yaz", &["open \"WhatsApp\" at \"whatsapp://send?phone={Ali}&text="]),
    ("Snapchat'i aç", &["open \"Snapchat\""]),
    ("Annemi arar mısın", &["open \"Telefon\" at \"tel:{Annem}\""]),
    ("Eşime mesaj at, on dakikaya oradayım", &["open \"Mesajlar\" at \"sms:{Eşim}&body="]),
    ("Taksim Meydanı'na nasıl giderim", &["open \"Harita\" at \"maps://?daddr="]),
    ("YouTube'da Barış Manço aç", &["find \"YouTube\" \"Barış Manço", "open \"YouTube\" at \"youtube://www.youtube.com/results?search_query="]),
    ("Dolar bugün kaç lira olmuş", &["web "]),
    ("Bu akşam Galatasaray'ın maçı var mı", &["web "]),
    ("Helsinki'de bugün açık eczane var mı", &["web "]),
    ("Telefonun şarjı ne durumda", &["phone \"battery\""]),
    ("Şunu kopyala: yarın onda buluşalım", &["copy \"yarın onda buluşalım\""]),
    ("Bluetooth'u kapat", &["fail "]),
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
            claude.ask(&prompt::opening(said, "Turkish", &[], &[], &Surroundings { now: "Friday 2026-12-25 10:12", plans: &[], facts: &[], before: "", maps: "", view: View::Nothing }), None).await.expect("asked");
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
