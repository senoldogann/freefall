//! Ways that worked before and do not fit any more in one place: what whoever thinks is told then, how often he is asked, and what is never gone around.
//!
//! What the real Claude makes of it: cargo test --features live-eval --test repair -- --ignored --nocapture

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::agent::{Agent, AgentError, Event, Outcome, Report, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::{Limits, Mode};
use freefall::core::numbers::Numbers;
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use phone::request::Voice;
use phone::scene::Scene;
use phone::{Fate, Fault, Pace, World, nowhere};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

/// To the first line, as measured on 2026-12-25.
const THINKS: Duration = Duration::from_millis(880);

/// An app that nobody can know. The update calls the first button otherwise, or shows what is new before anything else, or has nothing left of it.
const DEPOT: &str = r"
== fi.depom Depom
# depo
title Depom
[!yeni, !haber, !baska] button Raporlar -> raporlar
[yeni] button Belgeler -> raporlar
[haber] title Yenilikler
[haber] button Devam -> -haber
[baska] button Harita -> bos
button Ürünler -> bos
button Hesap -> bos
# raporlar
back
title Belgeler
button Satış -> bos
button Stok -> stok
button İade -> bos
# stok
back
title Stok
button Haftalık döküm -> bos
button Aylık sayım -> sayim
# sayim
back
title Aylık sayım
button Ayrıntılar -> bos
button Özet -> ozet
# ozet
back
title Özet
text Rafta 412 ürün var
# bos
back
title Boş
";
const DEPOT_SAID: &str = "Depom'da aylık sayımın özetini aç";
const DEPOT_WAY: &[&str] = &["open \"Depom\"", "tap \"Raporlar\"", "tap \"Stok\"", "tap \"Aylık sayım\"", "tap \"Özet\"", "done \"Özet açık.\""];
const HEALED_WAY: &[&str] = &["open \"Depom\"", "tap \"Belgeler\"", "tap \"Stok\"", "tap \"Aylık sayım\"", "tap \"Özet\"", "done \"Özet açık.\""];

const MESSAGE_SAID: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
const MESSAGE_WAY: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];
/// The same from a day on which the chats stood behind a button.
const OLD_MESSAGE_WAY: &[&str] = &["open \"WhatsApp\"", "tap \"Bütün konuşmalar\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];

const THE_REST: &str = "they are not carried out yet:\n";

fn depot(flags: &[&str]) -> World {
    World::staged(Scene::read(DEPOT), flags, &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO })
}

fn catalog() -> Catalog {
    let app = |id: &str, name: &str| App { bundle_id: id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app("fi.depom", "Depom"), app("net.whatsapp.WhatsApp", "WhatsApp")])
}

/// Knows only what stands before him: presses the first of these that is on the page, goes on with the lines he is told if there are any, and has to
/// look otherwise.
struct Reader {
    knows: &'static [&'static str],
    asked: Vec<String>,
    coming: std::vec::IntoIter<String>,
    ready: Instant,
}

impl Reader {
    fn new(knows: &'static [&'static str]) -> Self {
        Self { knows, asked: Vec::new(), coming: Vec::new().into_iter(), ready: Instant::now() }
    }
}

impl Mind for Reader {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        let page = message.rsplit_once("<screen>").and_then(|(_, page)| page.split_once("</screen>")).map_or("", |(page, _)| page);
        let rest = message.split_once(THE_REST).map(|(_, rest)| rest.lines().take_while(|line| !line.starts_with("If ")).map(str::to_owned).collect::<Vec<_>>());
        let next = self.knows.iter().position(|name| page.contains(&format!("button \"{name}\"")));
        let lines = match (next, rest) {
            (Some(at), Some(rest)) => [vec![format!("tap \"{}\"", self.knows[at])], rest].concat(),
            (Some(at), None) if at + 1 == self.knows.len() => vec![format!("tap \"{}\"", self.knows[at]), "done \"Açık.\"".to_owned()],
            (Some(at), None) => vec![format!("tap \"{}\"", self.knows[at]), "look".to_owned()],
            (None, _) => vec!["fail \"Bulamadım.\"".to_owned()],
        };
        self.asked.push(message.to_owned());
        (self.coming, self.ready) = (lines.into_iter(), Instant::now() + THINKS);
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        tokio::time::sleep_until(self.ready).await;
        Ok(self.coming.next())
    }
}

/// What else happens while a way is gone.
#[derive(Default, Clone, Copy)]
struct Around<'a> {
    /// What he says to every question. Without it he is not there.
    owner: Option<bool>,
    /// He stops it as soon as a line that begins like this is begun.
    stops_at: Option<&'a str>,
    faults: &'a [Fault],
}

struct Gone {
    /// `None` if this Mac stopped in the middle of it.
    report: Option<Result<Report, AgentError>>,
    took: Duration,
    moments: Vec<phone::Moment>,
}

impl Gone {
    fn outcome(&self) -> Option<&Outcome> {
        self.report.as_ref()?.as_ref().ok().map(|report| &report.outcome)
    }
}

async fn go<M: Mind>(world: &World, said: &str, way: &[&str], mind: &mut M, around: Around<'_>) -> Gone {
    go_judged(world, said, way, mind, None, around).await
}

/// Without a judge the owner is asked, if there is one.
async fn go_judged<M: Mind>(world: &World, said: &str, way: &[&str], mind: &mut M, mut judge: Option<Judge<M>>, around: Around<'_>) -> Gone {
    let (fate, catalog, seal, mut jobs) = (Fate::new(around.faults), catalog(), Seal::new(&[7; 32]), Passing::default());
    let mut phone = world.phone(&fate);
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let (stop, stopped) = watch::channel(false);
    let (ask, mut questions) = mpsc::unbounded_channel();
    let consent = Consent { mode: if judge.is_some() { Mode::Smart } else { Mode::Ask }, judge: judge.as_mut(), owner: around.owner.map(|_| ask) };
    let task = Task {
        numbers: &mut Numbers::default(),
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: way.iter().map(|line| (*line).to_owned()).collect(), limits: Limits { may_change: true, apps: None },
        consent, book: Book::new(&mut jobs, "a1", said, None), hands: None, web: None, vault: &[], stopped,
    };
    let notify = |event: Event| {
        if let (Event::Starting { what, .. }, Some(name)) = (&event, around.stops_at)
            && what.contains(name)
        {
            stop.send_replace(true);
        }
    };
    let start = Instant::now();
    let work = Agent::run(&mut phone, mind, &catalog, task, Start::Blank, &notify);
    tokio::pin!(work);
    let mut is_heard = false;
    let report = loop {
        tokio::select! {
            biased;
            () = fate.death() => break None,
            report = &mut work => break Some(report),
            Some((_, reply)) = questions.recv() => drop(reply.send(around.owner.unwrap_or_default())),
            () = fate.interruption(), if !is_heard => {
                is_heard = true;
                stop.send_replace(true);
            }
        }
    };
    Gone { report, took: start.elapsed(), moments: fate.moments() }
}

/// The button that was renamed is all that somebody has to think about.
#[tokio::test(start_paused = true)]
async fn one_button_that_is_called_otherwise_costs_one_thought() {
    let calm = go(&depot(&[]), DEPOT_SAID, DEPOT_WAY, &mut Reader::new(&[]), Around::default()).await;
    assert!(matches!(calm.outcome(), Some(Outcome::Done(_))));

    let mut reader = Reader::new(&["Belgeler", "Stok", "Aylık sayım", "Özet"]);
    let repaired = go(&depot(&["yeni"]), DEPOT_SAID, DEPOT_WAY, &mut reader, Around::default()).await;
    let report = repaired.report.expect("the Mac was there").expect("so was the phone");
    println!("{} thoughts, {:?}; without a change {:?}", report.thoughts, repaired.took, calm.took);
    assert!(matches!(report.outcome, Outcome::Done(_)) && report.page.contains("Rafta 412"), "{report:?}");
    assert_eq!((report.thoughts, reader.asked.len(), report.is_out_of_date, report.gap), (1, 1, true, None));
    // what the teacher gets has no trace of the line that did not work, and the lines he makes of it need nobody
    assert_eq!(report.way, HEALED_WAY);
    let again = go(&depot(&["yeni"]), DEPOT_SAID, HEALED_WAY, &mut Reader::new(&[]), Around::default()).await;
    assert_eq!(again.report.expect("the Mac").expect("the phone").thoughts, 0);
}

#[tokio::test(start_paused = true)]
async fn a_page_that_stands_before_the_known_one_costs_one_thought() {
    let mut voice = Voice::new(&["tap \"Devam\"", "tap \"Raporlar\"", "tap \"Stok\"", "tap \"Aylık sayım\"", "tap \"Özet\"", "done \"Açık.\""]);
    let gone = go(&depot(&["haber"]), DEPOT_SAID, DEPOT_WAY, &mut voice, Around::default()).await;
    assert!(matches!(gone.outcome(), Some(Outcome::Done(_))));
    assert!(voice.asked.len() == 1 && voice.asked[0].contains(&format!("{THE_REST}tap \"Stok\"\ntap \"Aylık sayım\"\ntap \"Özet\"\ndone \"Özet açık.\"\n")), "{:?}", voice.asked);
}

/// Nothing of the old way fits any more: he is told it once, and after that it goes on as if there had been none.
#[tokio::test(start_paused = true)]
async fn a_way_of_which_nothing_is_left_is_told_once() {
    let mut lost = Reader::new(&["Belgeler"]);
    let gone = go(&depot(&["baska"]), DEPOT_SAID, DEPOT_WAY, &mut lost, Around::default()).await;
    assert!(matches!(gone.outcome(), Some(Outcome::Failed(_))) && lost.asked.len() == 1);
    // and somebody who holds on to it all the same comes to an end
    let mut stubborn = Voice::new(&["tap \"Stok\"", "tap \"Aylık sayım\""]);
    let gone = go(&depot(&["baska"]), DEPOT_SAID, DEPOT_WAY, &mut stubborn, Around::default()).await;
    assert!(matches!(gone.outcome(), Some(Outcome::Failed(_))) && stubborn.asked.len() < 20, "{}", stubborn.asked.len());
    assert_eq!(stubborn.asked.iter().filter(|message| message.contains(THE_REST)).count(), 1);
}

#[tokio::test(start_paused = true)]
async fn his_no_is_not_gone_around() {
    let mut eager = Voice::new(&["tap \"Gönder\"", "done \"Yazdım.\""]);
    let world = World::new();
    let gone = go(&world, MESSAGE_SAID, MESSAGE_WAY, &mut eager, Around { owner: Some(false), ..Around::default() }).await;
    assert!(matches!(gone.outcome(), Some(Outcome::Failed(_))), "{:?}", gone.outcome());
    assert_eq!((eager.asked.len(), world.facts()), (0, Vec::new()));
    // nor is it after the way was repaired: there he is asked like anybody
    let mut repairs = Voice::new(&["tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "done \"Yazdım.\""]);
    repairs.then(&["fail \"Göndermedim.\""]);
    let world = World::new();
    let gone = go(&world, MESSAGE_SAID, OLD_MESSAGE_WAY, &mut repairs, Around { owner: Some(false), ..Around::default() }).await;
    assert!(matches!(gone.outcome(), Some(Outcome::Failed(_))) && world.facts().is_empty(), "{:?}", gone.outcome());
    // with his yes it is sent, once
    let world = World::new();
    let gone = go(&world, MESSAGE_SAID, OLD_MESSAGE_WAY, &mut Voice::new(&["tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]), Around { owner: Some(true), ..Around::default() }).await;
    assert!(matches!(gone.outcome(), Some(Outcome::Done(_))));
    assert_eq!(world.facts(), ["mesaj: Ali: Geliyorum"]);
}

/// Only what the page does not have is worth a repair. What the phone refuses for another reason comes without the lines that were to follow.
#[tokio::test(start_paused = true)]
async fn what_is_refused_is_not_told_with_the_rest() {
    let mut voice = Voice::new(&["fail \"Olmadı.\""]);
    let way = ["open \"Depom\"", "tap \"Raporlar\"", "type \"Stok\" \"TR…1326\"", "tap \"Stok\""];
    go(&depot(&[]), DEPOT_SAID, &way, &mut voice, Around::default()).await;
    assert!(voice.asked.len() == 1 && !voice.asked[0].contains(THE_REST), "{:?}", voice.asked);
}

/// Whether the line at hand works or not, nobody is asked anything after his stop.
#[tokio::test(start_paused = true)]
async fn nobody_repairs_what_he_has_stopped() {
    for (flags, name) in [(&["yeni"][..], "Raporlar"), (&[], "Stok"), (&[], "Özet")] {
        let mut voice = Voice::new(&["tap \"Belgeler\"", "done \"Açık.\""]);
        let gone = go(&depot(flags), DEPOT_SAID, DEPOT_WAY, &mut voice, Around { stops_at: Some(name), ..Around::default() }).await;
        assert_eq!((gone.outcome(), voice.asked.len()), (Some(&Outcome::Stopped), 0), "{name}");
    }
}

/// Every moment of a way that is repaired is hit by everything that can go wrong.
#[tokio::test(start_paused = true)]
async fn nothing_is_sent_twice_by_a_repaired_way() {
    let repairs = || Voice::new(&["tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]);
    let yes = || Judge::new(Voice::new(&["asked"]));
    let world = World::new();
    let calm = go_judged(&world, MESSAGE_SAID, OLD_MESSAGE_WAY, &mut repairs(), Some(yes()), Around::default()).await;
    assert_eq!((world.facts(), calm.report.expect("the Mac").expect("the phone").thoughts), (vec!["mesaj: Ali: Geliyorum".to_owned()], 1));
    let faults: Vec<Fault> = calm.moments.iter().enumerate().flat_map(|(at, moment)| moment.faults(at)).collect();
    for fault in &faults {
        let world = World::new();
        let gone = go_judged(&world, MESSAGE_SAID, OLD_MESSAGE_WAY, &mut repairs(), Some(yes()), Around { faults: &[*fault], ..Around::default() }).await;
        let count = world.count("mesaj: Ali: Geliyorum");
        assert!(count == world.facts().len() && count <= 1 && (count == 1 || !matches!(gone.outcome(), Some(Outcome::Done(_)))), "{fault:?}: {:?}, {:?}", world.facts(), gone.outcome());
    }
    println!("{} faults", faults.len());
}

/// The whole of it with the real Claude and the real teacher: a button that was renamed or a sheet that shows once, the habit that is made of it, and
/// the same request again.
#[cfg(feature = "live-eval")]
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn the_real_claude_repairs_a_habit() {
    use freefall::brain::{Brain, Thinker};
    use freefall::core::habit::{self, Habit};
    use freefall::core::{prompt, provider::SONNET};
    use freefall::teacher;

    let runs: usize = std::env::var("RUNS").ok().and_then(|runs| runs.parse().ok()).unwrap_or(3);
    let (thinker, now) = (Thinker::plan(SONNET), jiff::civil::DateTime::default());
    let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
    for (flags, later) in [(&["yeni"][..], &["yeni"][..]), (&["haber"], &[])] {
        let (mut thoughts, mut seconds, mut known_again) = (0, 0.0, 0);
        for _ in 0..runs {
            let known = Habit::new(DEPOT_SAID, list(DEPOT_WAY), now);
            let gone = go(&depot(flags), DEPOT_SAID, DEPOT_WAY, &mut Brain::start(&thinker, prompt::system()), Around::default()).await;
            let report = gone.report.expect("the Mac").expect("the phone");
            println!("{} thoughts in {:.1} s: {:?}", report.thoughts, gone.took.as_secs_f64(), report.way);
            assert!(report.page.contains("Rafta 412") && matches!(report.outcome, Outcome::Done(_) | Outcome::Answer(_)), "{:?}", report.outcome);
            (thoughts, seconds) = (thoughts + report.thoughts, seconds + gone.took.as_secs_f64());
            // as the service does it: what is not learned leaves the habit as it was
            let learned = match teacher::ready(DEPOT_SAID, &report, false, false) {
                Ok(ready) => teacher::lesson(&thinker, DEPOT_SAID, &[], &[], &ready, Some(&known)).await.expect("the teacher answers"),
                Err(why) => Err(why),
            };
            println!("  {learned:?}");
            let habits = learned.map_or_else(|_| vec![known.clone()], |(pattern, stretch)| habit::learned(std::slice::from_ref(&known), &pattern, stretch.lines, now));
            let (_, lines) = habit::recall(&habits, DEPOT_SAID, &[]).expect("it is known");
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            let again = go(&depot(later), DEPOT_SAID, &lines, &mut Voice::new(&["fail \"Olmadı.\""]), Around::default()).await;
            known_again += usize::from(again.report.expect("the Mac").expect("the phone").thoughts == 0);
        }
        println!("== {flags:?}: {:.1} thoughts, {:.1} s, {known_again} of {runs} without a thought the next time", thoughts as f64 / runs as f64, seconds / runs as f64);
    }
}
