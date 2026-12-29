//! What is done for an owner whose phone nobody can enter: his app is on the line, and there is no screen. With the real Claude:
//! cargo test --test afar -- --ignored --nocapture

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Instant;

use freefall::afar::{Afar, work_without_screen};
use freefall::agent::{Hands, Outcome};
use freefall::ax::{ObjectRef, Rect};
use freefall::brain::{Brain, Thinker};
use freefall::bridge::{BridgeDevice, BridgeOp, BridgeReply, BridgeSender};
use freefall::core::action::kind;
use freefall::core::order::Order;
use freefall::core::prompt::{self, OUT_OF_REACH, Surroundings, View};
use freefall::core::screen::{Item, Role, Screen};
use phone::request::{Team, carry_out_on};
use phone::scene::Scene;
use tokio::sync::mpsc;

const QUICK: phone::Pace = phone::Pace { answer: std::time::Duration::from_millis(12), blank: std::time::Duration::ZERO };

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

/// With local screen control (`BridgeDevice`), screen reads and typing work over a call.
#[tokio::test(start_paused = true)]
async fn bridge_device_reads_and_types_over_a_call() {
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
async fn over_a_long_line(world: &phone::World, said: &str, known: &[&str], thought: &'static [&'static str]) -> (Outcome, std::time::Duration, usize) {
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
    let mut team = Team::new(thought, &["asked"]);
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

/// The phone sees by itself that something else is in front, and a way that is known does not end with "done" then.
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
        let (outcome, took, asked) = over_a_long_line(&phone::World::new(), "Oraya git", &lines, &["fail \"nobody should think\""]).await;
        println!("{lines:?}: {asked} questions, {} ms", took.as_millis());
        assert!(matches!(outcome, Outcome::Done(_)) || lines.last().is_some_and(|line| line.starts_with("read")), "{lines:?}: {outcome:?}");
        assert!(asked <= most, "{lines:?}: {asked} questions instead of {most}");
    }
}

/// Over a line the frame goes ahead of the press, and the answer to it is not waited for: this phone gives none.
#[tokio::test(start_paused = true)]
async fn a_frame_is_asked_for_ahead_of_the_press() {
    let (sender, mut pump) = BridgeSender::new();
    let (mut device, mut own) = (BridgeDevice::new(sender), phone::World::new().phone(&phone::Fate::new(&[])));
    let there = tokio::spawn(async move {
        let mut asked = Vec::new();
        while let Ok((id, op)) = tokio::time::timeout(std::time::Duration::from_secs(5), pump.next()).await {
            asked.push(if matches!(op, BridgeOp::Mark { .. }) { "a frame" } else { op.name() });
            if !matches!(op, BridgeOp::Mark { .. }) {
                pump.answer(id, freefall::alone::perform(&mut own, op, "").await);
            }
        }
        asked
    });
    let known = ["open \"Preferences\"", "tap \"Genel\"", "done \"Açık.\""].map(str::to_owned).to_vec();
    let mut team = Team { shows_touches: true, ..Team::new(&["fail \"nobody should think\""], &["asked"]) };
    let report = carry_out_on(&mut device, "Oraya git", known, None, &mut team).await;
    assert_eq!(report.outcome, Outcome::Done("Açık.".into()));
    let asked = there.await.expect("the phone");
    let at = asked.iter().position(|name| *name == "a frame").expect("a frame");
    assert_eq!((asked.get(at + 1).copied(), asked.iter().filter(|name| **name == "a frame").count()), (Some("a press"), 1), "{asked:?}");
}

/// What the Mac has read after a press is the first of the two looks that have to agree, wherever the second one is taken. A page takes 60 ms as on the phone.
#[tokio::test(start_paused = true)]
async fn a_page_that_holds_still_is_not_looked_at_once_more() {
    let world = phone::World::paced(phone::Pace { answer: std::time::Duration::from_millis(20), blank: std::time::Duration::ZERO });
    let known = ["open \"mobiletimer\"", "tap \"Alarmlar\"", "open \"Preferences\"", "tap \"Genel\"", "tap \"Hakkında\"", "look"];
    let (outcome, took, _) = over_a_long_line(&world, "Oraya git", &known, &["done \"Açık.\""]).await;
    println!("three presses and a look: {} readings, {} ms", world.looks(), took.as_millis());
    // 6 readings and 1,900 ms before
    assert_eq!((outcome, world.looks()), (Outcome::Done("Açık.".into()), 5));
}

/// A page with three wheels, as for a pause between exercises.
const WHEELS: &str = "== com.apple.mobiletimer Saat\n# salon\ntitle Antrenman\nwheel Isınma = 0 dakika\nwheel Mola = 5 dakika\nwheel Esneme = 40 dakika\n";

/// A wheel is turned by the phone itself: over a long line every one of its many steps was two questions (27 s for four wheels, 2026-12-28).
#[tokio::test(start_paused = true)]
async fn a_wheel_is_turned_with_few_round_trips() {
    let world = phone::World::staged(Scene::read(WHEELS), &[], &[], QUICK);
    let lines = ["open \"Saat\"", "set \"Isınma\" \"25\"", "set \"Mola\" \"45\"", "set \"Esneme\" \"10\""];
    let (outcome, took, asked) = over_a_long_line(&world, "Salonda molaları ayarla", &lines, &["expect \"25 dakika\"", "expect \"45 dakika\"", "expect \"10 dakika\"", "done \"Ayarladım.\""]).await;
    println!("three wheels: {asked} questions, {} ms", took.as_millis());
    assert_eq!(outcome, Outcome::Done("Ayarladım.".into()));
    assert!(asked <= 14, "{asked} questions");
}

/// An app from before 2026-12-28 moves the wheel by one and says only that, and the Mac goes on by itself.
#[tokio::test(start_paused = true)]
async fn an_older_app_turns_a_wheel_step_by_step() {
    let world = phone::World::staged(Scene::read(WHEELS), &[], &[], QUICK);
    let (sender, mut pump) = BridgeSender::new();
    let (mut own, mut device) = (world.phone(&phone::Fate::new(&[])), BridgeDevice::new(sender));
    let there = tokio::spawn(async move {
        loop {
            let (id, op) = pump.next().await;
            let op = match op {
                BridgeOp::AxAsk { request, .. } => BridgeOp::AxAsk { request, turning: None },
                op => op,
            };
            pump.answer(id, freefall::alone::perform(&mut own, op, "").await);
        }
    });
    let known = ["open \"Saat\"", "set \"Mola\" \"9\""].map(str::to_owned).to_vec();
    let report = carry_out_on(&mut device, "Salonda molayı ayarla", known, None, &mut Team::new(&["expect \"9 dakika\"", "done \"Ayarladım.\""], &["asked"])).await;
    there.abort();
    assert_eq!(report.outcome, Outcome::Done("Ayarladım.".into()));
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
    ("Bundan sonra bana Kerem diye hitap et", &["done "]),
];

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn claude_does_what_can_be_done_and_says_what_cannot() {
    let mut wrong = Vec::new();
    for some in REQUESTS.chunks(5) {
        let answers = some.iter().map(|(said, _)| async move {
            let mut claude = Brain::start(&Thinker::plan(freefall::core::provider::SONNET), &prompt::SYSTEM);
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
