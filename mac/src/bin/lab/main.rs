//! Experiments on the owner's iPhone. Not part of the product. Everything here stays inside Settings and our own app,
//! and prints names only when asked to by `names`.

mod hands;

use std::time::{Duration, Instant};

use freefall::ax::{self, Act, Element, ObjectRef};
use freefall::core::action::Direction;
use freefall::core::command::{Command, Place};
use freefall::core::layout::Layout;
use freefall::core::screen::Screen;
use freefall::phone::{Phone, Spot};
use freefall::ports::Device;

use idevice::RsdService;
use idevice::diagnostics_relay::DiagnosticsRelayClient;
use idevice::os_trace_relay::OsTraceRelayClient;

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

async fn page(phone: &Phone, pid: Option<i64>) -> Outcome<Vec<Element>> {
    let root: ObjectRef = match pid {
        Some(pid) => ax::app_by_process(phone.eyes(), pid).await?,
        None => ax::front_app(phone.eyes()).await?,
    };
    Ok(ax::walk(phone.eyes(), root).await?)
}

fn labels(elements: &[Element]) -> Vec<&str> {
    elements.iter().map(|e| e.label.as_str()).collect()
}

fn find(elements: &[Element], names: &str) -> Outcome<Element> {
    // "Total@2" is the second thing of this name, such as a field below its caption
    let (names, number) = names.rsplit_once('@').and_then(|(name, number)| Some((name, number.parse::<usize>().ok()?))).unwrap_or((names, 1));
    let wanted: Vec<&str> = names.split('|').collect();
    // "#45" is anything of kind 45, a search field
    let kind = names.strip_prefix('#').and_then(|kind| kind.parse().ok());
    let mut hits = elements.iter().skip(1).filter(|e| Some(e.kind) == kind || wanted.contains(&e.label.as_str()) || wanted.contains(&e.identifier.as_str()));
    let hit = hits.nth(number - 1);
    hit.cloned().ok_or_else(|| format!("no {names:?} among {} elements", elements.len()).into())
}

/// When a page had changed, when two readings of it agreed, and how much is on it.
struct Came {
    changed: f64,
    ready: f64,
    elements: Vec<Element>,
}

/// Reads until the page differs from `before` and two readings agree. `None` if nothing changed.
async fn came(phone: &Phone, before: &[Element], start: Instant) -> Option<Came> {
    let mut changed = None;
    let mut last: Vec<Element> = before.to_vec();
    while ms(start) < 2500.0 {
        // an app that is just leaving or coming refuses, and is asked again
        let Ok(now) = page(phone, None).await else { continue };
        if labels(&now) != labels(before) {
            let changed = *changed.get_or_insert(ms(start));
            if labels(&now) == labels(&last) {
                return Some(Came { changed, ready: ms(start), elements: now });
            }
        }
        last = now;
    }
    None
}

async fn settled(phone: &Phone, before: &[Element], start: Instant) -> Outcome<String> {
    Ok(match came(phone, before, start).await {
        Some(Came { changed, ready, elements }) => format!("changed after {changed:.0} ms, ready after {ready:.0} ms, {} elements", elements.len()),
        None => "nothing changed in 2500 ms".into(),
    })
}

/// `log:<minutes> <file.tar>`: what iOS itself has noted in the last minutes, for `log show --archive`. It tells much about the owner, so it is
/// fetched for one question only, stays on this Mac and is deleted afterwards.
async fn fetch_log(udid: &str, minutes: u64, path: &str) -> Outcome<()> {
    let mut route = freefall::way::Way::new(udid, freefall::store::anywhere(udid)?).open().await?;
    let mut relay = OsTraceRelayClient::connect_rsd(&mut route.tunnel, &mut route.services).await?;
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs().saturating_sub(minutes * 60);
    let mut file = tokio::fs::File::create(path).await?;
    let start = Instant::now();
    relay.create_archive(&mut file, None, None, Some(since)).await?;
    tokio::io::AsyncWriteExt::flush(&mut file).await?;
    println!("{} KB in {:.0} ms", file.metadata().await?.len() / 1024, ms(start));
    Ok(())
}

/// `power`: how full the battery is, whether the phone is charging, and what it has given since the phone was started: so many mW added up in so many samples, one
/// a second and none on the charger. Two of these tell the mean between them; `tools/power.sh` does that.
async fn read_power(udid: &str) -> Outcome<()> {
    let mut route = freefall::way::Way::new(udid, freefall::store::anywhere(udid)?).open().await?;
    let mut relay = DiagnosticsRelayClient::connect_rsd(&mut route.tunnel, &mut route.services).await?;
    let battery = relay.ioregistry(None, None, Some("IOPMPowerSource")).await?.ok_or("the phone tells nothing about its battery")?;
    let number = |from: &plist::Dictionary, name: &str| {
        let names = || format!("the battery has no {name}, only {}", from.keys().map(String::as_str).collect::<Vec<_>>().join(" "));
        from.get(name).and_then(plist::Value::as_signed_integer).ok_or_else(names)
    };
    let sums = battery.get("PowerTelemetryData").and_then(plist::Value::as_dictionary).ok_or("the battery has no PowerTelemetryData")?;
    let is_charging = battery.get("ExternalConnected").and_then(plist::Value::as_boolean).ok_or("the battery has no ExternalConnected")?;
    // what the battery gives is written as a negative power
    let given = -number(sums, "AccumulatedBatteryDischarge")?;
    println!("{}\t{}\t{given}\t{}", number(&battery, "CurrentCapacity")?, u8::from(is_charging), number(sums, "BatteryDischargeAccumulatorCount")?);
    Ok(())
}

#[tokio::main]
async fn main() -> Outcome<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (udid, steps) = arguments.split_first().ok_or("usage: lab <UDID> step...")?;
    if let [step] = steps
        && let Some((minutes, path)) = step.strip_prefix("log:").and_then(|rest| rest.split_once(' '))
    {
        return fetch_log(udid, minutes.parse()?, path).await;
    }
    if steps == ["power"] {
        return read_power(udid).await;
    }
    if std::env::var("LOG").is_ok() {
        freefall::log::start();
    }
    let start = Instant::now();
    // `home`: only through the network at home, where the phone has to prove itself (src/neighbour.rs)
    if steps == ["home"] {
        let route = freefall::way::Way::new(udid, None).open().await?;
        println!("{:?} in {:.0} ms", route.kind, ms(start));
        return Ok(());
    }
    // `no-image`: takes Apple's developer image away, as an update of iOS does, to see that the phone brings it back
    if steps == ["no-image"] {
        let mut route = freefall::way::Way::new(udid, freefall::store::anywhere(udid)?).open().await?;
        println!("taken off: {}", freefall::image::take_off(&mut route).await?);
        return Ok(());
    }
    let mut phone = Phone::connect(&mut freefall::way::Way::new(udid, freefall::store::anywhere(udid)?)).await?;
    println!("connected in {:.0} ms", ms(start));
    // "-" takes the steps from the standard input, so that one connection serves for all of them
    let told: Box<dyn Iterator<Item = String>> = if steps == ["-"] { Box::new(std::io::stdin().lines().map_while(Result::ok)) } else { Box::new(steps.iter().cloned()) };
    for step in told {
        let (what, rest) = step.split_once(':').unwrap_or((&step, ""));
        let result = run(&mut phone, what, rest).await;
        println!("{step}: {}", result.unwrap_or_else(|error| format!("FAILED {error}")));
    }
    Ok(())
}

/// What iOS calls an element, without the names of apps in it.
fn masked(identifier: &str) -> String {
    identifier.split(':').map(|part| if part.contains('.') { "<app>" } else if part.len() > 30 { "<long>" } else { part }).collect::<Vec<_>>().join(":")
}

/// What an element is, without any text of it.
fn built(element: &Element) -> String {
    let Element { kind, traits, frame, .. } = element;
    // the icons of the home screen are called like their apps
    let identifier = if *kind == 44 { "<icon>".to_owned() } else { masked(&element.identifier) };
    format!("kind {kind} traits {traits:x} id {identifier:?} label of {} at {:.0},{:.0} {:.0}x{:.0}, {} children", element.label.chars().count(), frame.x, frame.y, frame.width, frame.height, element.children.len())
}

/// `leaves:<app>`: opens the app and asks again and again what runs, each time over a connection of its own as somebody would who asks once. Tells how long iOS still counts
/// the app from before as being in front, so how much time ours has to ask who was there when a button has opened it.
async fn leaves(phone: &mut Phone, bundle: &str) -> Outcome<String> {
    let before = ax::front_app(phone.eyes()).await?.pid;
    let (tunnel, services) = (phone.way().tunnel.clone(), phone.way().services.clone());
    let start = Instant::now();
    let asking = tokio::spawn(async move {
        let mut told = Vec::new();
        while ms(start) < 3000.0 {
            let asked = ms(start);
            let running = freefall::front::running(tunnel.clone(), &services).await;
            told.push((asked, ms(start), running.map(|all| all.into_iter().filter(|process| process.is_in_front).collect::<Vec<_>>())));
        }
        told
    });
    let opened = phone.open(bundle, None).await?;
    let took = ms(start);
    let mut lines = format!("opened after {took:.0} ms");
    for (asked, answered, front) in asking.await? {
        lines += &match front {
            Some(front) => {
                let is_there = |pid| front.iter().any(|process| process.pid == pid);
                // Apple's own by name; of the others only that there is one
                let others: Vec<&str> = front.iter().filter(|process| ![before, opened].contains(&process.pid)).map(|process| process.app.as_deref().map_or("<nameless>", |app| if app.starts_with("com.apple.") { app } else { "<app>" })).collect();
                format!("\n   asked at {asked:.0}, told at {answered:.0} ms: the one before {}, the new one {}, others {}", is_there(before), is_there(opened), others.join(" "))
            }
            None => format!("\n   asked at {asked:.0}, no answer by {answered:.0} ms"),
        };
    }
    Ok(lines)
}

async fn run(phone: &mut Phone, what: &str, rest: &str) -> Outcome<String> {
    let start = Instant::now();
    Ok(match what {
        "open" => {
            let (bundle, link) = rest.split_once(' ').map_or((rest, None), |(bundle, link)| (bundle, Some(link)));
            let before = page(phone, None).await.unwrap_or_default();
            let start = Instant::now();
            phone.open(bundle, link).await?;
            format!("asked in {:.0} ms, {}", ms(start), settled(phone, &before, start).await?)
        }
        // type:<name>=<text>: focus and paste
        "type" => {
            let (name, text) = rest.split_once('=').ok_or("type:name=text")?;
            let target = find(&page(phone, None).await?, name)?;
            if !target.is_focused {
                ax::act(phone.eyes(), target.object, Act::Press).await?;
                while !ax::look_at(phone.eyes(), target.object).await?.is_focused && ms(start) < 2000.0 {}
            }
            let focused = ms(start);
            let typing = phone.prepare_typing(text).await?;
            phone.paste(typing, target.object, text).await?;
            format!("focused in {focused:.0} ms, typed in {:.0} ms, field reads {:?}", ms(start) - focused, ax::look_at(phone.eyes(), target.object).await?.value)
        }
        "leaves" => leaves(phone, rest).await?,
        "sleep" => {
            tokio::time::sleep(Duration::from_millis(rest.parse()?)).await;
            "ok".into()
        }
        "read" => {
            let elements = page(phone, None).await?;
            format!("{} elements in {:.0} ms", elements.len(), ms(start))
        }
        // Apple's own apps by name; of the others only how many there are
        "apps" => {
            let apps = phone.apps().await?;
            let (apple, others): (Vec<_>, Vec<_>) = apps.iter().partition(|app| app.bundle_id.starts_with("com.apple."));
            let names: Vec<String> = apple.iter().map(|app| format!("{}={}", app.name, app.bundle_id.trim_start_matches("com.apple."))).collect();
            format!("{:.0} ms, {} others, Apple: {}", ms(start), others.len(), names.join(", "))
        }
        // twice:<n>: how long a page takes the first time, and with the skeleton of that reading, each n times
        "twice" => {
            let times: usize = rest.parse()?;
            let (mut first, mut again, mut lines) = (Vec::new(), Vec::new(), 0);
            for _ in 0..times {
                let start = Instant::now();
                let screen = freefall::agent::read(phone, "", &Screen::default()).await?;
                first.push(ms(start));
                let start = Instant::now();
                lines = freefall::agent::read(phone, "", &screen).await?.items.len();
                again.push(ms(start));
            }
            first.sort_by(f64::total_cmp);
            again.sort_by(f64::total_cmp);
            format!("{lines} lines, first {:.0} ({:.0} to {:.0}), again {:.0} ({:.0} to {:.0})", first[times / 2], first[0], first[times - 1], again[times / 2], again[0], again[times - 1])
        }
        // to the top, by touching the status bar
        "top" => {
            let before = page(phone, None).await?;
            let start = Instant::now();
            phone.touch(Spot { x: 0.25, y: 0.012 }, Duration::ZERO).await?;
            format!("done in {:.0} ms, {}", ms(start), settled(phone, &before, start).await?)
        }
        "pagedown" | "pageup" => {
            let before = page(phone, None).await?;
            // without a name: whatever is in the middle of the page
            let target = if rest.is_empty() { before[before.len() / 2].clone() } else { find(&before, rest)? };
            let start = Instant::now();
            let did = ax::act(phone.eyes(), target.object, if what == "pagedown" { Act::PageDown } else { Act::PageUp }).await?;
            format!("did {did} in {:.0} ms, {}", ms(start), settled(phone, &before, start).await?)
        }
        // picture:<file>: only for our own app and Settings
        "picture" => {
            let png = phone.picture().await?;
            std::fs::write(rest, &png)?;
            format!("{} KB in {:.0} ms", png.len() / 1024, ms(start))
        }
        // where the time of a small picture goes; nothing of it is kept
        "develop" => phone.small_picture().await?.1.to_string(),
        // only the headings of the page and how much is on it
        "title" => {
            let screen = freefall::agent::read(phone, "", &Screen::default()).await?;
            let titles: Vec<&str> = screen.items.iter().filter(|item| item.role.name() == "title").map(|item| item.label.as_str()).take(2).collect();
            format!("{titles:?}, {} items", screen.items.len())
        }
        "lock" => {
            phone.lock().await?;
            tokio::time::sleep(Duration::from_millis(1500)).await;
            format!("locked: {}", phone.is_locked().await?)
        }
        // keys:66 or keys:e3+04: one combination, in hexadecimal
        "keys" => {
            let keys: Vec<u16> = rest.split('+').map(|key| u16::from_str_radix(key, 16)).collect::<Result<_, _>>()?;
            phone.press_keys(&[&keys]).await?;
            "pressed".into()
        }
        // how many of the ten digits can be pressed, and what kind of page this is
        "keypad" => {
            let elements = page(phone, None).await?;
            let digits = ('0'..='9').filter(|digit| elements.iter().any(|e| e.label == digit.to_string())).count();
            let fields = elements.iter().filter(|e| [49, 50].contains(&e.kind)).count();
            format!("{digits} digits, {fields} fields, {} elements", elements.len())
        }
        // brings the keypad of a locked phone and types nothing
        "ask" => format!("keypad {} after {:.0} ms", phone.ask_for_passcode().await?.is_some(), ms(start)),
        "locked" => format!("{} in {:.0} ms", phone.is_locked().await?, ms(start)),
        // the page as the model reads it
        "show" => freefall::core::screen::render(&freefall::agent::read(phone, "", &Screen::default()).await?),
        // the kinds on the page and how often each occurs, without any text
        "kinds" => {
            let elements = page(phone, None).await?;
            let mut kinds = std::collections::BTreeMap::new();
            elements.iter().for_each(|e| *kinds.entry(e.kind).or_insert(0) += 1);
            format!("{kinds:?}")
        }
        // the value of one thing
        "value" => {
            let target = find(&page(phone, None).await?, rest)?;
            format!("value {:?}, focused {}, traits {:x}", target.value, target.is_focused, target.traits)
        }
        "names" => {
            let elements = page(phone, None).await?;
            elements.iter().map(|e| format!("\n   {}{:?} = {:?} [{}] kind {} traits {:x}", "  ".repeat(e.depth), e.label, e.value, e.identifier, e.kind, e.traits)).collect()
        }
        "press" | "touch" => {
            let before = page(phone, None).await?;
            let target = find(&before, rest)?;
            let start = Instant::now();
            if what == "press" {
                ax::act(phone.eyes(), target.object, Act::Press).await?;
            } else {
                let (x, y) = target.frame.center();
                phone.touch(Spot { x: x / before[0].frame.width, y: y / before[0].frame.height }, Duration::ZERO).await?;
            }
            format!("done in {:.0} ms, {}", ms(start), settled(phone, &before, start).await?)
        }
        // hold:<x>,<y>,<ms>: a finger that stays, in thousandths of the screen
        "hold" => {
            let numbers: Vec<u32> = rest.split(',').map(str::parse).collect::<Result<_, _>>()?;
            let &[x, y, time] = numbers.as_slice() else { return Err("hold:x,y,ms".into()) };
            phone.touch(Spot { x: f64::from(x) / 1000.0, y: f64::from(y) / 1000.0 }, Duration::from_millis(time.into())).await?;
            "held".into()
        }
        // button:<page>,<number>,<ms>: a button of the case that is held, by its numbers in the tables of HID, in hexadecimal
        "button" => {
            let numbers: Vec<&str> = rest.split(',').collect();
            let &[page, number, time] = numbers.as_slice() else { return Err("button:page,number,ms".into()) };
            phone.hold_button(u64::from_str_radix(page, 16)?, u64::from_str_radix(number, 16)?, Duration::from_millis(time.parse()?)).await?;
            "held".into()
        }
        // drag:<x1>,<y1>,<x2>,<y2>,<ms>: a finger that moves, in thousandths of the screen
        "drag" => {
            let numbers: Vec<u32> = rest.split(',').map(str::parse).collect::<Result<_, _>>()?;
            let &[x1, y1, x2, y2, time] = numbers.as_slice() else { return Err("drag:x1,y1,x2,y2,ms".into()) };
            let spot = |x: u32, y: u32| Spot { x: f64::from(x) / 1000.0, y: f64::from(y) / 1000.0 };
            phone.drag(spot(x1, y1), spot(x2, y2), Duration::from_millis(time.into())).await?;
            "moved".into()
        }
        // panel:<home|controls|notifications|apps>: what iOS lays over whatever is open, and how much of it can be read
        "panel" => {
            let place = match rest { "home" => Place::Home, "controls" => Place::Controls, "notifications" => Place::Notifications, "apps" => Place::Apps, _ => return Err("which one?".into()) };
            phone.perform(&Command::Show(place)).await?;
            let shown = ms(start);
            tokio::time::sleep(Duration::from_millis(700)).await;
            let root = ax::front_app(phone.eyes()).await?;
            let is_ios = ax::bundle_id(phone.eyes(), root).await? == "com.apple.springboard";
            let elements = ax::walk(phone.eyes(), root).await.unwrap_or_default();
            let rows: String = elements.iter().take(40).map(|element| format!("\n     {}", built(element))).collect();
            format!("asked in {shown:.0} ms, in front is {}, {} elements{rows}", if is_ios { "iOS itself" } else { "an app" }, elements.len())
        }
        // scan:<columns>,<rows>,<from y>,<to y>: the controls in Control Center, with their names
        "scan" => {
            let n: Vec<f64> = rest.split(',').map(str::parse).collect::<Result<_, _>>()?;
            let &[columns, rows, from, to] = n.as_slice() else { return Err("scan:columns,rows,from,to".into()) };
            let elements = ax::scan(phone.eyes(), ax::Rect { x: 40.0, y: from, width: 360.0, height: to - from }, columns as u32, rows as u32).await?;
            let took = ms(start);
            let is_control = elements.iter().any(|element| ["flashlight", "focus-module"].contains(&element.identifier.as_str()));
            let rows: String = elements.iter().map(|e| if is_control { format!("\n     {:?} = {:?} [{}] kind {} at {:.0},{:.0} {:.0}x{:.0}", e.label, e.value, e.identifier, e.kind, e.frame.x, e.frame.y, e.frame.width, e.frame.height) } else { format!("\n     {}", built(e)) }).collect();
            format!("{} in {took:.0} ms{rows}", elements.len())
        }
        // hit:<x>,<y>: what is at this place, in points
        "hit" => {
            let (x, y) = rest.split_once(',').ok_or("hit:x,y")?;
            match ax::at(phone.eyes(), (x.parse()?, y.parse()?)).await? {
                Some(object) => format!("{} in {:.0} ms", built(&ax::look_at(phone.eyes(), object).await?), ms(start)),
                None => "nothing".into(),
            }
        }
        // whole: the page of the web in front in one answer. How long it takes, how much of it lies off the screen, and whether it holds what the usual reading shows. Numbers only, no
        // text of it
        "whole" => {
            let start = Instant::now();
            let usual = page(phone, None).await?;
            let mut lines = format!("the usual reading: {} elements in {:.0} ms", usual.len(), ms(start));
            let height = usual[0].frame.height;
            let root = ax::front_app(phone.eyes()).await?;
            let start = Instant::now();
            let app = ax::nodes(&ax::snapshot(phone.eyes(), root, &[ax::native::LABEL]).await?);
            lines += &format!("\n     the app: {} nodes in {:.0} ms", app.len(), ms(start));
            let mut stops = Vec::new();
            for part in app.iter().filter_map(|node| node.object).filter(|object| object.pid != root.pid) {
                let start = Instant::now();
                match ax::snapshot(phone.eyes(), part, &[ax::native::LABEL, ax::native::VALUE, ax::native::TRAITS, ax::native::FRAME]).await {
                    Ok(answer) => {
                        let took = ms(start);
                        let nodes = ax::nodes(&answer);
                        let stands = ax::stops(&nodes).cloned().collect::<Vec<_>>();
                        lines += &format!("\n     inside it: {} nodes, {} deep, in {took:.0} ms, {} to stop at", nodes.len(), nodes.iter().map(|node| node.depth).max().unwrap_or_default(), stands.len());
                        // a page may leave something out until somebody comes near (`content-visibility: auto`), and only its own length and what stands far away show it
                        let ends = |all: &mut dyn Iterator<Item = &ax::Node>| all.filter_map(|node| node.frame).map(|frame| frame.y + frame.height).fold(f64::NEG_INFINITY, f64::max);
                        let nameless = stands.iter().filter(|node| node.label.trim().is_empty() && node.value.trim().is_empty()).count();
                        lines += &format!(
                            "\n     the page itself is {:?}; the lowest of its boxes ends at {:.0}, the last thing at {:.0}; {nameless} things without a word; what it keeps back: {:?}",
                            nodes.first().and_then(|node| node.frame).map(|frame| (frame.y.round(), frame.height.round())), ends(&mut nodes.iter().skip(1)), ends(&mut stands.iter()),
                            ax::told_by(phone.eyes(), part).await.map(|told| told.map(|told| told.untold)).ok().flatten(),
                        );
                        stops.extend(stands);
                    }
                    Err(error) => lines += &format!("\n     inside it: refused after {:.0} ms: {error}", ms(start)),
                }
            }
            // another way in, should the element in the app lead nowhere: by the process that the things on the page belong to
            if let Some(process) = usual.iter().map(|element| element.object.pid).find(|pid| *pid != root.pid) {
                let start = Instant::now();
                let told = match ax::app_by_process(phone.eyes(), process).await {
                    Ok(top) => match ax::snapshot(phone.eyes(), top, &[ax::native::LABEL, ax::native::VALUE, ax::native::TRAITS, ax::native::FRAME]).await {
                        Ok(answer) => format!("{} nodes", ax::nodes(&answer).len()),
                        Err(error) => format!("no answer: {error}"),
                    },
                    Err(error) => format!("no such app: {error}"),
                };
                lines += &format!("\n     by the process of the page: {told} in {:.0} ms", ms(start));
            }
            let is_seen = |y: f64| (0.0..height).contains(&y);
            let middle = |stop: &ax::Node| stop.frame.map(|frame| frame.center().1);
            let kinds = |all: Vec<String>| {
                let mut counted = std::collections::BTreeMap::new();
                all.into_iter().for_each(|kind| *counted.entry(kind).or_insert(0) += 1);
                counted.into_iter().map(|(kind, count)| format!("{count} {kind}")).collect::<Vec<_>>().join(", ")
            };
            let shown: Vec<_> = usual.iter().filter(|element| element.object.pid != root.pid && element.children.is_empty() && is_seen(element.frame.center().1)).collect();
            let missing = shown.iter().filter(|element| !stops.iter().any(|stop| stop.object == Some(element.object)));
            let more = stops.iter().filter(|stop| middle(stop).is_some_and(is_seen) && !usual.iter().any(|element| stop.object == Some(element.object)));
            lines += &format!(
                "\n     {} above the screen, {} below, {} without a place; of {} that the usual reading shows there missing: {}; on the screen and not in the usual reading: {}",
                stops.iter().filter(|stop| middle(stop).is_some_and(|y| y < 0.0)).count(), stops.iter().filter(|stop| middle(stop).is_some_and(|y| y >= height)).count(),
                stops.iter().filter(|stop| stop.frame.is_none()).count(), shown.len(),
                kinds(missing.map(|element| format!("type {} traits {:x}", element.kind, element.traits)).collect()), kinds(more.map(|stop| format!("traits {:x}", stop.traits)).collect()),
            );
            let start = Instant::now();
            let asked = stops.iter().filter_map(|stop| Some(ax::Stop { object: stop.object?, letters: 0, told: None, frame: stop.frame })).collect::<Vec<_>>();
            match ax::read_these(phone.eyes(), root, asked).await {
                Ok(page) => {
                    let took = ms(start);
                    let off = page.elements.iter().skip(1).filter(|element| !is_seen(element.frame.center().1));
                    let (mut without_a_place, mut silent, mut all) = (0, 0, 0);
                    for element in off {
                        all += 1;
                        without_a_place += usize::from(element.frame.width < 1.0);
                        silent += usize::from(element.label.is_empty() && element.value.is_empty());
                    }
                    lines += &format!("\n     each of them asked as usual: {} in {took:.0} ms; off the screen {all}, of these {without_a_place} without a place and {silent} without a word", page.elements.len() - 1);
                    // what came with the first answer beside what each of them says when it is asked
                    let pairs: Vec<_> = stops.iter().filter_map(ax::Node::told).filter_map(|told| page.elements.iter().find(|element| element.object == told.object).map(|element| (told, element))).collect();
                    let differ = |what: &str, is_other: &dyn Fn(&ax::Element, &ax::Element) -> bool| format!("{what} {}", pairs.iter().filter(|(told, element)| is_other(told, element)).count());
                    let near = |a: f64, b: f64| (a - b).abs() < 1.0;
                    lines += &format!(
                        "\n     of these {} are known already; other than when asked: {}\n     still to be asked: {}",
                        pairs.len(),
                        [
                            differ("label", &|told, element| told.label != element.label), differ("value", &|told, element| told.value != element.value),
                            differ("traits", &|told, element| told.traits != element.traits),
                            differ("place", &|told, element| !near(told.frame.x, element.frame.x) || !near(told.frame.y, element.frame.y) || !near(told.frame.height, element.frame.height)),
                            differ("a hint", &|_, element| !element.placeholder.is_empty()), differ("the cursor", &|_, element| element.is_focused), differ("things in it", &|_, element| !element.children.is_empty()),
                            differ("a kind of its own", &|_, element| ![0, 42, 43, 48].contains(&element.kind)),
                        ].join(", "),
                        kinds(stops.iter().filter(|stop| stop.told().is_none()).map(|stop| format!("traits {:x}", stop.traits)).collect()),
                    );
                }
                Err(error) => lines += &format!("\n     refused after {:.0} ms: {error}", ms(start)),
            }
            lines
        }
        // read-down:<screens>: what one such line of the agent takes, and with LOG=1 where its time goes. Numbers only
        "read-down" => {
            let now = freefall::agent::shown(phone, ax::read_front(phone.eyes(), &Default::default()).await?, "");
            let start = Instant::now();
            let read = phone.read_on("", now, Direction::Down, rest.parse()?, 24_000, None).await?;
            format!("{} lines, {} letters in {:.0} ms, {}, {} to press out of sight", read.found.len(), read.found.iter().map(String::len).sum::<usize>(), ms(start), if read.is_all { "all of it" } else { "not all of it" }, read.left.len())
        }
        // reach:<screens>: goes down so many screens and then asks for one thing of each of them by itself, without scrolling back: how long until it stands on the screen, and
        // whether it is still the same thing under the same number
        "reach" => {
            let screens: usize = rest.parse()?;
            let mut now = freefall::agent::read(phone, "", &Screen::default()).await?;
            let height = now.frame.height;
            let (mut passed, mut lines) = (Vec::new(), String::new());
            for at in 0..screens {
                let from_middle = |item: &&freefall::core::screen::Item| (item.frame.center().1 - height / 2.0).abs();
                let is_known = |item: &&freefall::core::screen::Item| !item.role.is_passive() && passed.iter().all(|(_, old): &(usize, freefall::core::screen::Item)| old.object != item.object);
                if let Some(item) = now.items.iter().filter(is_known).min_by(|a, b| from_middle(a).total_cmp(&from_middle(b))) {
                    passed.push((at, item.clone()));
                }
                let start = Instant::now();
                now = phone.read_on("", now, Direction::Down, 1, usize::MAX, None).await?.now;
                lines += &format!("\n     screen {}: {:.0} ms, {} items", at + 1, ms(start), now.items.len());
            }
            for (at, item) in passed.iter().rev().step_by(2).chain(passed.iter().step_by(2)) {
                let was = ax::look_at(phone.eyes(), item.object).await?.frame.center().1;
                let start = Instant::now();
                let did = ax::act(phone.eyes(), item.object, Act::ScrollToVisible).await;
                let asked = ms(start);
                let mut there = None;
                while there.is_none() && ms(start) < 1500.0 {
                    let y = ax::look_at(phone.eyes(), item.object).await?.frame.center().1;
                    there = (60.0..height - 90.0).contains(&y).then(|| (ms(start), y));
                }
                let screen = freefall::agent::read(phone, "", &now).await?;
                let is_same = screen.items.iter().any(|other| other.object == item.object && other.label == item.label);
                lines += &format!("\n     from screen {at}, {}: said {did:?} after {asked:.0} ms, was at {was:.0}, there {}, read after {:.0} ms, still the same {is_same}", item.role.name(), there.map_or_else(|| "NEVER".to_owned(), |(ms, y)| format!("after {ms:.0} ms at {y:.0}")), ms(start));
            }
            lines
        }
        // how the home screen is told, and whether it would come back the same. Nothing is changed
        "icons" => {
            let (told, installed) = phone.home_screen().await?;
            let layout = Layout::read(&told).ok_or("nobody can read this")?;
            let library: Vec<&str> = layout.library(&installed).iter().map(|app| app.id.as_str()).collect();
            // it is taken in another form than it is told
            let written = layout.written(&library);
            let part = |name: &str| written.as_dictionary().and_then(|fields| fields.get(name)).cloned().unwrap_or_else(|| plist::Value::Array(Vec::new()));
            let lists: Vec<plist::Value> = std::iter::once(part("buttonBar")).chain(part("iconLists").as_array().cloned().unwrap_or_default()).collect();
            let again = Layout::read(&plist::Value::Array(lists));
            let text = layout.described(&installed);
            format!("in {:.0} ms: {} lines, {} letters, {} apps on it, {} only in the library, the same again: {}", ms(start), text.lines().count(), text.len(), layout.ids().len(), library.len(), again.is_some_and(|again| again.holds_the_same(&layout)))
        }
        // titles:<file>: opens the links of Ayarlar in a file, a name, a tab and a link on each line, and tells the heading of each
        "titles" => {
            for line in std::fs::read_to_string(rest)?.lines() {
                let Some((name, link)) = line.split_once('\t') else { continue };
                let start = Instant::now();
                phone.open("com.apple.Preferences", Some(link)).await?;
                let (mut last, mut times) = (String::new(), 0);
                while ms(start) < 2600.0 && times < 2 {
                    tokio::time::sleep(Duration::from_millis(90)).await;
                    let nothing = Screen::default();
                    let reading = freefall::agent::read(phone, "", &nothing);
                    let Ok(Ok(screen)) = tokio::time::timeout(Duration::from_millis(1500), reading).await else {
                        phone.reopen_eyes().await?;
                        continue;
                    };
                    let title = screen.items.iter().find(|item| item.role.name() == "title").map(|item| item.label.clone()).unwrap_or_default();
                    times = if title == last && ms(start) > 700.0 { times + 1 } else { 0 };
                    last = title;
                }
                println!("   {name}: {last} [{:.0} ms]", ms(start));
            }
            "done".into()
        }
        // motion, motion:on, motion:off: whether iOS moves less, and what it was before that was changed
        "motion" => {
            let was = hands::less_motion(phone).await?;
            if !rest.is_empty() {
                hands::move_less(phone, rest == "on").await?;
            }
            if was { "on" } else { "off" }.into()
        }
        // hands:<what>: one row of the table of tools/hands.sh. All of it happens in Ayarlar
        "hands" => hands::row(phone, rest).await?,
        other => return Err(format!("unknown step {other}").into()),
    })
}
