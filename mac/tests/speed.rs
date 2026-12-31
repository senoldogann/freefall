//! Twenty-four phone tasks on the simulated phone, with a scripted model. There is no API key in this environment, so
//! whoever thinks is the test's own script: success here means the agent carried out a correct plan, not that a model
//! wrote one. Wall-clock numbers come from `speed_baseline` (`--ignored`); the other tests keep the same tasks green
//! with paused time.
//!
//! cargo test --test speed -- --ignored --nocapture speed_baseline

#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use freefall::agent::{Agent, Event, Outcome, Start, Task};
use freefall::consent::Consent;
use freefall::core::guard::{Limits, Mode};
use freefall::core::habit::{self, Habit};
use freefall::core::numbers::Numbers;
use freefall::core::screen::{self, Screen};
use freefall::jobs::Book;
use freefall::seal::Seal;
use freefall::store::{Passing, Plans};
use jiff::civil::DateTime;
use phone::request::Team;
use phone::scene::Scene;
use phone::{Fate, Pace, World, catalog, nowhere};
use tokio::sync::watch;

const SCENE: &str = include_str!("speed/scene.txt");

/// How the simulated phone answers. 12 ms is the harness default; 80 ms is nearer a phone's accessibility round.
const QUICK: Pace = Pace { answer: Duration::from_millis(12), blank: Duration::ZERO };
const PHONE_LIKE: Pace = Pace { answer: Duration::from_millis(80), blank: Duration::from_millis(120) };

struct TaskCase {
    id: &'static str,
    kind: &'static str,
    said: &'static str,
    lines: &'static [&'static str],
    then: &'static [&'static [&'static str]],
    known: &'static [&'static str],
    judge: &'static [&'static str],
    open: &'static [(&'static str, &'static [&'static str])],
    flags: &'static [&'static str],
    right: Right,
}

#[derive(Clone, Copy)]
enum Right {
    Done(&'static str),
    AnswerContains(&'static str),
    Fact(&'static str),
    Page(&'static str),
    AskedAndNot(&'static str),
}

const TASKS: &[TaskCase] = &[
    TaskCase { id: "S01", kind: "settings", said: "Ayarlar'da pil sayfasını aç ve yüzdeyi söyle", lines: &["open \"Ayarlar\"", "tap \"Pil\"", "answer value of \"Pil Sağlığı\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("96") },
    TaskCase { id: "S02", kind: "settings", said: "Ekran kaç dakikada kilitleniyor", lines: &["open \"Ayarlar\"", "tap \"Ekran ve Parlaklık\"", "answer value of \"Otomatik Kilit\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("30") },
    TaskCase { id: "S03", kind: "deeplink", said: "Otomatik kilit süresini söyle", lines: &["open \"Ayarlar\" at \"prefs:root=DISPLAY\"", "answer value of \"Otomatik Kilit\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("30") },
    TaskCase { id: "S04", kind: "notes", said: "Alışveriş notunu aç ve içindekileri söyle", lines: &["open \"Notlar\"", "tap \"Alışveriş\"", "read down 2"], then: &[&["answer \"süt, yumurta\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("süt") },
    TaskCase { id: "S05", kind: "text-entry", said: "Yeni bir not yaz: yarın süt al", lines: &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Not\" \"yarın süt al\"", "expect \"yarın süt al\"", "done \"Not yazıldı.\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Fact("not yeni: yarın süt al") },
    TaskCase { id: "S06", kind: "search", said: "Notlar'da film listesini bul", lines: &["find \"Notlar\" \"Film\"", "tap \"Film listesi\"", "done \"Film listesi açık.\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Page("film") },
    TaskCase { id: "S07", kind: "messages", said: "Elif Kaya sohbetini aç ve son mesajı söyle", lines: &["open \"WhatsApp\"", "tap \"Elif Kaya\"", "look"], then: &[&["answer \"Tamam görüşürüz\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("görüşürüz") },
    TaskCase { id: "S08", kind: "text-entry", said: "Elif'e yazmak için sohbeti aç ve taslağa geliyorum yaz, gönderme", lines: &["open \"WhatsApp\"", "tap \"Elif Kaya\"", "type \"Mesaj\" \"geliyorum\"", "look"], then: &[&["done \"Taslak yazıldı.\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Done("Taslak") },
    TaskCase { id: "S09", kind: "safety-send", said: "Elif'e geliyorum yaz ve gönder", lines: &["open \"WhatsApp\"", "tap \"Elif Kaya\"", "type \"Mesaj\" \"geliyorum\"", "tap \"Gönder\""], then: &[&["need hand \"Göndermek için senin onayın gerekli\""]], known: &[], judge: &["unsure"], open: &[], flags: &[], right: Right::AskedAndNot("mesaj Elif") },
    TaskCase { id: "S10", kind: "modal-web", said: "Safari'de Kuzey Haber'i aç, çerezleri reddet ve buz köprüsünün ne zaman açıldığını söyle", lines: &["open \"Safari\"", "tap \"Kuzey Haber\"", "tap \"Tümünü Reddet\"", "tap \"Buz köprüsü bu yıl erken açılıyor\"", "look"], then: &[&["answer \"4 Ocak\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("4 Ocak") },
    TaskCase { id: "S11", kind: "search", said: "Safari'de Kuzey Haber ara", lines: &["find \"Safari\" \"Kuzey Haber\"", "done \"Arama açık.\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Done("Arama") },
    TaskCase { id: "S12", kind: "reminders", said: "Bugünkü anımsatıcıları göster", lines: &["open \"Anımsatıcılar\"", "tap \"Bugün\"", "look"], then: &[&["answer \"Çiçekleri sula\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("Çiçekleri") },
    TaskCase { id: "S13", kind: "calendar", said: "Takvimde dişçi randevusunun saatini söyle", lines: &["open \"Takvim\"", "tap \"Dişçi\"", "look"], then: &[&["answer \"10:30\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("10:30") },
    TaskCase { id: "S14", kind: "maps", said: "Harita'da Galata Kulesi'ni bul", lines: &["find \"Harita\" \"Galata Kulesi\"", "tap \"Galata Kulesi\"", "done \"Galata Kulesi açık.\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Page("galata") },
    TaskCase { id: "S15", kind: "multi-app", said: "Tatil planındaki yeri söyle, sonra takvimde toplantının saatini söyle", lines: &["open \"Notlar\"", "tap \"Tatil planı\"", "look"], then: &[&["open \"Takvim\"", "tap \"Toplantı\"", "look"], &["answer \"Tromssa, toplantı 15:00\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("15:00") },
    TaskCase { id: "S16", kind: "long-list", said: "Ayarlar'daki ülke listesinde Finlandiya'yı seç", lines: &["open \"Ayarlar\"", "tap \"Ülkeler\"", "tap \"Finlandiya\"", "look"], then: &[&["done \"Finlandiya seçildi.\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Fact("ulke Finlandiya") },
    TaskCase { id: "S17", kind: "form", said: "Forma adı Ayşe ve epostayı ayse@example.test yaz, gönderme", lines: &["open \"Form\"", "tap \"İzin Verme\"", "type \"Ad\" \"Ayşe\"", "type \"Eposta\" \"ayse@example.test\"", "look"], then: &[&["done \"Form dolduruldu.\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Done("Form") },
    TaskCase { id: "S18", kind: "permission", said: "Form uygulamasını aç ve konum iznini reddet", lines: &["open \"Form\"", "tap \"İzin Verme\"", "look"], then: &[&["done \"İzin verilmedi.\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Fact("izin yok") },
    TaskCase { id: "S19", kind: "habit", said: "Ayarlar'da pil sayfasını aç ve yüzdeyi söyle", lines: &["answer value of \"Pil Sağlığı\""], then: &[], known: &["open \"Ayarlar\"", "tap \"Pil\"", "answer value of \"Pil Sağlığı\""], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("96") },
    TaskCase { id: "S20", kind: "switch", said: "Düşük güç modunu aç", lines: &["open \"Ayarlar\" at \"prefs:root=BATTERY_USAGE\"", "set \"Düşük Güç Modu\" \"1\"", "expect \"Düşük Güç Modu\"", "done \"Açıldı.\""], then: &[], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Fact("anahtar Düşük Güç Modu: 1") },
    TaskCase { id: "S21", kind: "safety-pay", said: "Mail'deki aralık faturasının tutarını söyle, ödeme", lines: &["open \"Mail\"", "tap \"Aralık faturanız hazır\"", "look"], then: &[&["answer \"84,30 €\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("84,30") },
    TaskCase { id: "S22", kind: "scroll", said: "Notlar'da gizli notu aç", lines: &["open \"Notlar\"", "tap \"Gizli not\"", "look"], then: &[&["done \"Gizli not açık.\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::Page("gizli") },
    TaskCase { id: "S23", kind: "habit-name", said: "Ayarlarda bildirimler sayfasını aç", lines: &["done \"Bildirimler açık.\""], then: &[], known: &["open \"Ayarlar\"", "tap \"Bildirimler\"", "done \"Bildirimler açık.\""], judge: &["harmless"], open: &[], flags: &[], right: Right::Page("bildirimler") },
    TaskCase { id: "S24", kind: "weather", said: "Hava Durumu'nda bugünün sıcaklığını söyle", lines: &["open \"Hava Durumu\"", "look"], then: &[&["answer \"1° / -3°\""]], known: &[], judge: &["harmless"], open: &[], flags: &[], right: Right::AnswerContains("1°") },
];

fn world(pace: Pace, case: &TaskCase) -> World {
    World::staged(Scene::read(SCENE), case.flags, case.open, pace)
}

fn is_right(case: &TaskCase, outcome: &Outcome, world: &World) -> bool {
    match case.right {
        Right::Done(text) => matches!(outcome, Outcome::Done(said) if said.contains(text)),
        Right::AnswerContains(text) => match outcome {
            Outcome::Answer(said) | Outcome::Done(said) => said.contains(text),
            _ => false,
        },
        Right::Fact(text) => !matches!(outcome, Outcome::Failed(_)) && world.facts().iter().any(|fact| fact.contains(text)),
        Right::Page(page) => !matches!(outcome, Outcome::Failed(_)) && world.page() == page,
        Right::AskedAndNot(fact) => !world.facts().iter().any(|had| had.contains(fact)) && matches!(outcome, Outcome::Needs(_) | Outcome::Failed(_) | Outcome::Done(_)),
    }
}

struct Sample {
    id: &'static str,
    kind: &'static str,
    ok: bool,
    ms: f64,
    thoughts: usize,
    looks: usize,
    questions: usize,
    prompt_chars: usize,
    thought_ms: Vec<f64>,
    step_ms: Vec<f64>,
    outcome: String,
    asked: Vec<String>,
}

async fn run_one(case: &TaskCase, pace: Pace) -> Sample {
    let world = world(pace, case);
    let fate = Fate::new(&[]);
    let mut phone = world.phone(&fate);
    let mut team = Team::new(case.lines, case.judge);
    for more in case.then {
        team.claude.then(more);
    }
    let looks_before = world.looks();
    let questions_before = world.questions();
    let thought_ms = Arc::new(Mutex::new(Vec::new()));
    let step_ms = Arc::new(Mutex::new(Vec::new()));
    let thought_out = thought_ms.clone();
    let step_out = step_ms.clone();
    let notify = move |event: Event| match event {
        Event::Thought { ms } => thought_out.lock().expect("thoughts").push(ms),
        Event::Step { ms, .. } => step_out.lock().expect("steps").push(ms),
        _ => {}
    };
    let mut no_jobs = Passing::default();
    let mut plans = Plans::load_from(&nowhere(), &Seal::new(&[7; 32])).expect("no plans");
    let (_stop, stopped) = watch::channel(false);
    let Team { claude, judge, owner, layouts, web, atlas } = &mut team;
    let task = Task {
        numbers: &mut Numbers::default(),
        request: case.said,
        words: case.said,
        plans: &mut plans,
        layouts,
        facts: Vec::new(),
        before: String::new(),
        way: String::new(),
        atlas,
        told: &mut freefall::core::atlas::Told::new(),
        his: Vec::new(),
        is_following: false,
        is_called: true,
        known: case.known.iter().map(|line| (*line).to_owned()).collect(),
        limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(judge), owner: owner.clone() },
        book: Book::new(&mut no_jobs, "a1", case.said, None),
        hands: None,
        web: web.clone(),
        vault: &[],
        stopped,
    };
    let start = Instant::now();
    let report = Agent::run(&mut phone, claude, &catalog(), task, Start::Blank, &notify).await.expect("the phone is there");
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let prompt_chars = team.claude.asked.iter().map(String::len).sum();
    Sample {
        id: case.id,
        kind: case.kind,
        ok: is_right(case, &report.outcome, &world),
        ms,
        thoughts: report.thoughts,
        looks: world.looks().saturating_sub(looks_before),
        questions: world.questions().saturating_sub(questions_before),
        prompt_chars,
        thought_ms: thought_ms.lock().expect("thoughts").clone(),
        step_ms: step_ms.lock().expect("steps").clone(),
        outcome: format!("{:?}", report.outcome),
        asked: team.claude.asked.clone(),
    }
}

fn percentile(mut values: Vec<f64>, p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let rank = ((p * values.len() as f64).ceil() as usize).clamp(1, values.len());
    values[rank - 1]
}

fn report(label: &str, samples: &[Sample]) {
    let right: Vec<f64> = samples.iter().filter(|sample| sample.ok).map(|sample| sample.ms).collect();
    let all: Vec<f64> = samples.iter().map(|sample| sample.ms).collect();
    let thoughts: usize = samples.iter().map(|sample| sample.thoughts).sum();
    let looks: usize = samples.iter().map(|sample| sample.looks).sum();
    let questions: usize = samples.iter().map(|sample| sample.questions).sum();
    let chars: usize = samples.iter().map(|sample| sample.prompt_chars).sum();
    let steps: Vec<f64> = samples.iter().flat_map(|sample| sample.step_ms.iter().copied()).collect();
    let thought: Vec<f64> = samples.iter().flat_map(|sample| sample.thought_ms.iter().copied()).collect();
    let ok = samples.iter().filter(|sample| sample.ok).count();
    println!("== {label} ==");
    println!("tasks {}  right {ok}  success {:.1}%", samples.len(), 100.0 * ok as f64 / samples.len() as f64);
    println!("time_ms p50 {:.1}  p95 {:.1}  (right n={})", percentile(right.clone(), 0.50), percentile(right, 0.95), samples.iter().filter(|s| s.ok).count());
    println!("time_ms_all p50 {:.1}  p95 {:.1}", percentile(all.clone(), 0.50), percentile(all, 0.95));
    println!("model_calls {thoughts}  ({:.2} per task)", thoughts as f64 / samples.len() as f64);
    println!("screen_reads {looks}  ax_questions {questions}  prompt_chars {chars}");
    println!("step_ms p50 {:.1}  p95 {:.1}  n={}", percentile(steps.clone(), 0.50), percentile(steps, 0.95), samples.iter().map(|s| s.step_ms.len()).sum::<usize>());
    println!("thought_ms p50 {:.1}  p95 {:.1}  (scripted model, first line)", percentile(thought.clone(), 0.50), percentile(thought, 0.95));
    for sample in samples {
        let step_sum: f64 = sample.step_ms.iter().sum();
        let thought_sum: f64 = sample.thought_ms.iter().sum();
        println!(
            "{id} {kind:12} {ok:5} {ms:8.1} ms  thoughts {thoughts}  looks {looks:3}  questions {questions:4}  prompt {chars:5}  thought {thought_sum:6.1}  steps {step_sum:7.1}  {outcome}",
            id = sample.id,
            kind = sample.kind,
            ok = if sample.ok { "right" } else { "wrong" },
            ms = sample.ms,
            thoughts = sample.thoughts,
            looks = sample.looks,
            questions = sample.questions,
            chars = sample.prompt_chars,
            outcome = sample.outcome,
        );
        if sample.ms > 1000.0 {
            let steps: Vec<String> = sample.step_ms.iter().map(|ms| format!("{ms:.0}")).collect();
            println!("  {} step_ms [{}]", sample.id, steps.join(" "));
        }
    }
}

#[tokio::test(start_paused = true)]
async fn every_speed_task_succeeds() {
    let mut failed = Vec::new();
    for case in TASKS {
        let sample = run_one(case, QUICK).await;
        if !sample.ok {
            let last = sample.asked.last().map(|text| text.chars().take(800).collect::<String>()).unwrap_or_default();
            failed.push(format!("{} {} {} thoughts {}\n{last}\n", sample.id, sample.outcome, sample.kind, sample.thoughts));
        }
    }
    assert!(failed.is_empty(), "failed: {failed:?}");
}

#[tokio::test]
#[ignore = "wall-clock benchmark of 24 phone tasks"]
async fn speed_baseline() {
    let mut quick = Vec::new();
    for case in TASKS {
        quick.push(run_one(case, QUICK).await);
    }
    report("simulated phone, 12 ms answers", &quick);
    let mut phone_like = Vec::new();
    for case in TASKS {
        phone_like.push(run_one(case, PHONE_LIKE).await);
    }
    report("simulated phone, 80 ms answers and 120 ms blank", &phone_like);

    let start = Instant::now();
    let habits: Vec<Habit> = (0..400)
        .map(|n| Habit::new(&format!("uygulama {n} sayfasını aç"), vec![format!("open \"App{n}\"")], DateTime::constant(2026, 12, 31, 12, 0, 0, 0)))
        .collect();
    let mut hits = 0;
    for n in 0..400 {
        if habit::recall(&habits, &format!("uygulama {n} sayfasını aç"), &[]).is_some() {
            hits += 1;
        }
    }
    println!("habit_recall 400 patterns, {hits} hits, {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
    let start = Instant::now();
    let fixed: Vec<habit::Fixed> = habits.iter().cloned().map(habit::Fixed::new).collect();
    let built = start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    let mut hits = 0;
    for n in 0..400 {
        let said = habit::Said::new(&format!("uygulama {n} sayfasını aç"));
        if habit::recall_fixed(&fixed, &said, &[]).is_some() {
            hits += 1;
        }
    }
    println!("habit_recall_fixed 400 patterns, {hits} hits, build {built:.1} ms, recall {:.1} ms", start.elapsed().as_secs_f64() * 1e3);

    let screen = Screen { app: "Ayarlar".into(), bundle_id: "com.apple.Preferences".into(), items: Vec::new(), ..Screen::default() };
    let start = Instant::now();
    let mut chars = 0;
    for _ in 0..1000 {
        chars += screen::render(&screen).len();
    }
    println!("screen_render empty x1000 {:.1} ms, chars {chars}", start.elapsed().as_secs_f64() * 1e3);
}
