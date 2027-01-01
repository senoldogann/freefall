//! What our reader and the agent make of a real iOS, without a phone: Safari in a simulator, with pages of the test's own. A simulator answers the same questions as an iPhone, and the
//! calendar of iOS turned out to be another one there than what other tools tell of it (2026-12-31).
//!
//! In `mac`: ../tools/light-simulator.sh nothing cargo test --test real_ios -- --ignored --nocapture --test-threads=1
//! HANDS names the program that opens apps and moves fingers (github.com/callstack/agent-device), where it is not `agent-device`.

#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;
#[allow(dead_code, reason = "arena.rs needs the rest of it")]
mod simulator;

use std::path::Path;
use std::time::{Duration, Instant};

use freefall::agent::Outcome;
use freefall::phone::Spot;
use freefall::ax::{self, Act, Element};
use freefall::ports::Device;
use phone::request::{Team, carry_out_on};
use simulator::SimulatorPhone;

/// A phone with this page open. `None` where nobody has started a simulator.
async fn open(page: &str) -> Option<SimulatorPhone> {
    if std::env::var("SIMULATOR").is_err() {
        println!("skipped, there is no simulator");
        return None;
    }
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("index.html"), page).expect("written");
    let opened = SimulatorPhone::start(&folder, None).await.expect("a simulator with Safari");
    std::fs::remove_dir_all(&folder).expect("removed");
    Some(opened)
}

#[tokio::test]
#[ignore = "wants a simulator"]
async fn a_day_and_a_time_are_chosen_on_the_calendar_of_ios() {
    let page = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Trip</title><h1>Trip</h1>
<label>Day <input id="day" type="date" value="2027-03-08"></label><label>Leaving from <input id="time" type="time" value="08:00"></label>
<label>Way back <input id="back" type="date" value="2027-12-30"></label><label>Date of birth <input id="birth" type="date"></label><p id="box"></p>
<button type="button" onclick="this.append(' for ' + [day, time, back, birth, since].map((field) => field.value).join(' and '))">Search</button>
<script>function ask(day) {
  box.innerHTML = `<label>Living there since <input id="since" type="date" value="${day}"></label>`;
  since.onchange = () => ask(since.value);
}
ask("");</script>"#;
    let Some(mut phone) = open(page).await else { return };
    // a day in another month, a quarter of an hour that is nearer the other way round, a day behind the turn of the year, one of long ago, and one in a field that the page writes anew each time
    let mut team = Team::new(&[r#"set "Day" "19.5.2027""#, r#"set "Leaving from" "10:45""#, r#"set "Way back" "Jan 2, 2028""#, r#"set "Date of birth" "1985-04-07""#, r#"type "Living there since" "2025-05-01""#, r#"tap "Search""#, "look"], &["harmless"]);
    team.claude.then(&["done \"Done.\""]);
    let start = Instant::now();
    let report = carry_out_on(&mut phone, "Search for a trip.", Vec::new(), None, &mut team).await;
    let told = team.claude.asked.last().expect("asked");
    println!("{:?} after {:?}\n{told}", report.outcome, start.elapsed());
    assert!(report.outcome == Outcome::Done("Done.".into()) && told.contains("Search for 2027-05-19 and 10:45 and 2028-01-02 and 1985-04-07 and 2025-05-01"));
}

/// Only one field is on the screen at a time, and the keyboard is up for the next one.
#[tokio::test]
#[ignore = "wants a simulator"]
async fn a_long_form_is_filled_in_with_the_keyboard_of_ios() {
    let far = |part: usize| (1..=30).map(|line| format!("<p>Line {part}.{line} of what has to be known.</p>")).collect::<String>();
    let [first, second, third] = [1, 2, 3].map(far);
    let page = format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Form</title><h1 id="heading">Form</h1>
<label>Name <input id="who"></label>{first}<label>Email <input id="email"></label>{second}<label>Date of birth <input id="birth" type="date"></label>{third}
<button type="button" onclick="heading.append(' of ' + [who, email, birth].map((field) => field.value).join(' '))">Send</button>"#);
    let Some(mut phone) = open(&page).await else { return };
    let mut team = Team::new(&["read down 9"], &["harmless"]);
    team.claude.then(&[r#"type "Name" "Robin""#, r#"type "Date of birth" "1985-04-07""#, "scroll top", r#"type "Email" "robin@example.test""#, r#"tap "Send""#, "look"]);
    team.claude.then(&["done \"Done.\""]);
    let start = Instant::now();
    let report = carry_out_on(&mut phone, "Fill in this form.", Vec::new(), None, &mut team).await;
    let told = team.claude.asked.last().expect("asked");
    println!("{:?} after {:?}\n{told}", report.outcome, start.elapsed());
    // wherever the page stands now
    assert!(phone.said().await.expect("a page").contains("Form of Robin robin@example.test 1985-04-07"));
}

/// What stands in a field already is replaced, and what was read further down is called by its own name there. The bars of Safari are small once a finger has moved the page.
#[tokio::test]
#[ignore = "wants a simulator"]
async fn a_field_is_written_over_and_the_page_goes_to_its_top() {
    let page = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Money</title><h1 id="heading">Money</h1><input type="search" id="search" placeholder="Search the shop"><label>Own money <input id="own" inputmode="decimal" value="0"></label>
<main></main><label>Name <input id="who" value="Robin"></label><button type="button" onclick="heading.append(' of ' + own.value + ' from ' + who.value + ' for ' + search.value)">Send</button><footer></footer>
<script>for (const part of ["main", "footer"]) document.querySelector(part).innerHTML = Array.from({ length: 40 }, (_, at) => `<p>Line ${at} of the ${part}.</p>`).join("");</script>"#;
    let Some(mut phone) = open(page).await else { return };
    for _ in 0..2 {
        phone.slide(Spot { x: 0.5, y: 0.7 }, Spot { x: 0.5, y: 0.3 }).await.expect("a finger");
    }
    let mut team = Team::new(&["scroll top", "look"], &["harmless"]);
    team.claude.then(&[r#"type "Search the shop" "lamps""#, r#"type "Own money" "800""#, r#"type "Name" "Asha""#, r#"tap "Send""#, "look"]);
    team.claude.then(&["done \"Done.\""]);
    let start = Instant::now();
    let report = carry_out_on(&mut phone, "Fill in this form.", Vec::new(), None, &mut team).await;
    let at_the_top = &team.claude.asked[1];
    println!("{:?} after {:?}\n{at_the_top}\n{}", report.outcome, start.elapsed(), team.claude.asked.last().expect("asked"));
    let said = phone.said().await.expect("a page");
    assert!(at_the_top.contains(r#"title "Money""#) && said.contains("Money of 800 from Asha for lamps"), "{said}");
}

/// Safari has a button for the way back, and a finger from the edge took 2 s in vain here. On the first page there is none.
#[tokio::test]
#[ignore = "wants a simulator"]
async fn the_page_before_comes_back() {
    let page = r##"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Lamps</title><h1>Lamps</h1><p><a href="#globe">Globe</a></p><p><a href="#clamp">Clamp</a></p>
<script>const show = () => { document.querySelector("h1").textContent = { "#globe": "Globe, 700 lumens", "#clamp": "Clamp, 1100 lumens" }[location.hash] ?? "Lamps"; }; onhashchange = show; show();</script>"##;
    let Some(mut phone) = open(page).await else { return };
    let mut team = Team::new(&[r#"tap "Globe""#, "read down 5", "back", r#"tap "Clamp""#, "read down 5", "back", "look"], &["harmless"]);
    team.claude.then(&["back"]);
    team.claude.then(&["done \"Done.\""]);
    let start = Instant::now();
    let report = carry_out_on(&mut phone, "Which lamp is brighter?", Vec::new(), None, &mut team).await;
    let asked = &team.claude.asked;
    println!("{:?} after {:?}\n{}\n{}", report.outcome, start.elapsed(), asked[1], asked[2]);
    assert!(["700 lumens", "1100 lumens", r#"title "Lamps""#].iter().all(|told| asked[1].contains(told)) && asked[2].contains("there is no page to go back to"));
}

/// The lines of an earlier run in the arena once more, without a model, to see how long each of them takes: REPLAY names the notes of that run, TASK the task.
#[tokio::test]
#[ignore = "wants a simulator and the notes of a run"]
async fn the_lines_of_a_run_again() {
    let (Ok(notes), Ok(task)) = (std::env::var("REPLAY"), std::env::var("TASK")) else { return };
    let notes: &'static str = std::fs::read_to_string(notes).expect("the notes").leak();
    // what was done between two thoughts was written in one
    let lines = notes.split(" thought, ").skip(1).map(|between| between.lines().filter_map(line_of).collect::<Vec<_>>());
    let plans: Vec<&'static [&'static str]> = lines.filter(|lines| !lines.is_empty()).map(|lines| &*lines.leak()).collect();
    let mut phone = SimulatorPhone::start(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../benchmark/arena"), None).await.expect("a simulator with Safari");
    phone.prepare(&task, 1).await.expect("the task");
    let mut team = Team::new(plans[0], &["harmless"]);
    plans[1..].iter().for_each(|lines| team.claude.then(lines));
    team.claude.then(&["done \"Done.\""]);
    let start = Instant::now();
    let report = carry_out_on(&mut phone, "Do the same once more.", Vec::new(), None, &mut team).await;
    println!("{:?} after {:?}", report.outcome, start.elapsed());
}

/// The line of a step in the notes of a run, if it was carried out: `14.4 tap "A1": ok, 832 ms`.
fn line_of(note: &'static str) -> Option<&'static str> {
    let (at, step) = note.split_once(' ')?;
    let (line, _) = step.strip_suffix(" ms")?.rsplit_once(": ok, ")?;
    at.parse::<f64>().ok()?;
    Some(line.trim_end_matches(" (chosen after looking at the page)"))
}

/// For whoever wants to know what the agent makes of a page: `PAGE=http://… LINES='tap "Next"; read down 5 | back; look'`, with a stroke between two answers.
#[tokio::test]
#[ignore = "wants a simulator, PAGE and LINES"]
async fn the_agent_does_lines() {
    let (Ok(page), Ok(lines), Some(mut phone)) = (std::env::var("PAGE"), std::env::var("LINES"), open("<!doctype html><title>Nothing</title><p>Nothing.</p>").await) else { return };
    phone.show(&page).await.expect("a page");
    tokio::time::sleep(Duration::from_millis(800)).await;
    let answers: Vec<&'static [&'static str]> = lines.leak().split('|').map(|answer| &*answer.split(';').map(str::trim).collect::<Vec<_>>().leak()).collect();
    let mut team = Team::new(answers[0], &["harmless"]);
    answers[1..].iter().for_each(|lines| team.claude.then(lines));
    team.claude.then(&["done \"Done.\""]);
    let start = Instant::now();
    let report = carry_out_on(&mut phone, "Do these lines.", Vec::new(), None, &mut team).await;
    println!("{:?} after {:?}\n{}", report.outcome, start.elapsed(), team.claude.asked[1..].join("\n---\n"));
}

/// For whoever wants to know how iOS tells of something: `DO="open https://…; press Day; show; up Ay; show"`, each on what is called so.
#[tokio::test]
#[ignore = "wants a simulator and DO"]
async fn lines_are_carried_out() {
    let (Ok(lines), Some(mut phone)) = (std::env::var("DO"), open("<!doctype html><title>Nothing</title><p>Nothing.</p>").await) else { return };
    for line in lines.split(';').map(str::trim) {
        let (verb, name) = line.split_once(' ').unwrap_or((line, ""));
        let act = match verb {
            "press" => Act::Press,
            "up" => Act::Increment,
            "down" => Act::Decrement,
            "bring" => Act::ScrollToVisible,
            "on" => Act::PageDown,
            "open" => {
                phone.show(name).await.expect("a page");
                continue;
            }
            "app" => {
                phone.open(name, None).await.expect("an app");
                continue;
            }
            "wait" => {
                tokio::time::sleep(Duration::from_millis(name.parse().expect("milliseconds"))).await;
                continue;
            }
            // all that the app in front consists of, as far as iOS gives it away in one answer
            "tree" => {
                let app = ax::front_app(phone.eyes()).await.expect("an app");
                let page = ax::snapshot(phone.eyes(), app, &[ax::native::LABEL, ax::native::VALUE, ax::native::TRAITS, ax::native::FRAME]).await.expect("a tree");
                for node in ax::nodes(&page) {
                    println!("{}{:?} {:#x} {:?} = {:?} {:?}", "  ".repeat(node.depth), node.object.map(|object| (object.pid, object.id)), node.traits, node.label, node.value, node.frame.map(|frame| [frame.x, frame.y, frame.width, frame.height].map(f64::round)));
                }
                continue;
            }
            // the same as VoiceOver goes through it
            "order" => {
                for element in ax::read_front(phone.eyes(), &ax::Skeleton::default()).await.expect("an order").elements {
                    let ax::Rect { x, y, width, height } = element.frame;
                    println!("{}{:?} kind {} traits {:#x} {:?} = {:?} called {:?} ({x:.0}, {y:.0}, {width:.0}, {height:.0})", "  ".repeat(element.depth), (element.object.pid, element.object.id), element.kind, element.traits, element.label, element.value, element.identifier);
                }
                continue;
            }
            // and what a page of the web says of itself, also of what lies outside of the screen
            "page" => {
                for web in ax::webs(phone.eyes(), ax::front_app(phone.eyes()).await.expect("an app")).await.expect("pages") {
                    for stop in ax::told_by(phone.eyes(), web).await.expect("a page").into_iter().flat_map(|told| told.stops) {
                        println!("{:?} {:?}", stop.told.map(|told| told.label), stop.frame.map(|frame| [frame.x, frame.y, frame.width, frame.height].map(f64::round)));
                    }
                }
                continue;
            }
            "show" => {
                for element in phone.front().await.expect("a page").iter().skip(1).filter(|element| element.children.is_empty()) {
                    let ax::Rect { x, y, width, height } = element.frame;
                    println!("kind {} traits {:#x} {:?} = {:?} hint {:?} called {:?} ({x:.0}, {y:.0}, {width:.0}, {height:.0})", element.kind, element.traits, element.label, element.value, element.placeholder, element.identifier);
                }
                continue;
            }
            _ => panic!("no such line: {line}"),
        };
        let all = phone.everything().await.expect("a page");
        let is_meant = |element: &&Element| (element.label == name || element.value == name) && (element.has(ax::traits::LINK) || !element.has(ax::traits::TEXT));
        let Some(element) = all.iter().find(is_meant) else { panic!("nothing is called \"{name}\"") };
        let start = Instant::now();
        println!("{line}: {:?} after {:?}", ax::act(phone.eyes(), element.object, act).await, start.elapsed());
    }
}
