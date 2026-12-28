//! Experiments on the owner's iPhone. Not part of the product. Everything here stays inside Settings and our own app,
//! and prints names only when asked to by `names`.

use std::time::{Duration, Instant};

use freefall::ax::{self, Act, Element, ObjectRef};
use freefall::core::action::Direction;
use freefall::core::command::{Command, Place};
use freefall::core::layout::Layout;
use freefall::core::screen::Screen;
use freefall::phone::{Phone, Spot};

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
    let wanted: Vec<&str> = names.split('|').collect();
    // "#45" is anything of kind 45, a search field
    let kind = names.strip_prefix('#').and_then(|kind| kind.parse().ok());
    let hit = elements.iter().skip(1).find(|e| Some(e.kind) == kind || wanted.contains(&e.label.as_str()) || wanted.contains(&e.identifier.as_str()));
    hit.cloned().ok_or_else(|| format!("no {names:?} among {} elements", elements.len()).into())
}

/// Reads until the page differs from `before` and two readings agree.
async fn settled(phone: &Phone, before: &[Element], start: Instant) -> Outcome<String> {
    let mut changed = None;
    let mut last: Vec<Element> = before.to_vec();
    while ms(start) < 2500.0 {
        let Ok(now) = page(phone, None).await else { continue };
        if labels(&now) != labels(before) {
            let first = *changed.get_or_insert(ms(start));
            if labels(&now) == labels(&last) {
                return Ok(format!("changed after {first:.0} ms, ready after {:.0} ms, {} elements", ms(start), now.len()));
            }
        }
        last = now;
    }
    Ok("nothing changed in 2500 ms".into())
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
    let mut opened = Vec::new();
    // "-" takes the steps from the standard input, so that one connection serves for all of them
    let told: Box<dyn Iterator<Item = String>> = if steps == ["-"] { Box::new(std::io::stdin().lines().map_while(Result::ok)) } else { Box::new(steps.iter().cloned()) };
    for step in told {
        let (what, rest) = step.split_once(':').unwrap_or((&step, ""));
        let result = run(&mut phone, what, rest, &mut opened).await;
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

/// By how many points most of what stands on both pages has moved. No text of it is printed.
fn went(before: &Screen, after: &Screen) -> String {
    let mut moves: Vec<i64> = after.items.iter().filter(|item| !item.label.is_empty()).filter_map(|item| {
        let mut same = before.items.iter().filter(|old| old.label == item.label && old.role == item.role);
        same.next().filter(|_| same.next().is_none()).map(|old| (old.frame.y - item.frame.y).round() as i64)
    }).filter(|by| by.abs() > 2).collect();
    moves.sort_unstable();
    match moves.get(moves.len() / 2) {
        Some(by) => format!("went {by} points ({} on both of {} and {})", moves.len(), before.items.len(), after.items.len()),
        None => format!("shares nothing that moved (items {} and {})", before.items.len(), after.items.len()),
    }
}

async fn run(phone: &mut Phone, what: &str, rest: &str, opened: &mut Vec<i64>) -> Outcome<String> {
    let start = Instant::now();
    Ok(match what {
        "open" => {
            let (bundle, link) = rest.split_once(' ').map_or((rest, None), |(bundle, link)| (bundle, Some(link)));
            let before = page(phone, None).await.unwrap_or_default();
            let start = Instant::now();
            let pid = phone.open(bundle, link).await?;
            opened.push(pid);
            format!("asked in {:.0} ms, {}", ms(start), settled(phone, &before, start).await?)
        }
        // early:<bundle>[ <name>]: when iOS says that this app is in front, and when the app itself answers and has <name> on its page
        "early" => {
            let (bundle, name) = rest.split_once(' ').ok_or("early:bundle name")?;
            let pid = phone.open(bundle, None).await?;
            let asked = ms(start);
            let (mut answered, mut had, mut front, mut tries) = (None, None, None, 0);
            while ms(start) < 4000.0 && (had.is_none() || front.is_none()) {
                tries += 1;
                if had.is_none()
                    && let Ok(Ok(elements)) = tokio::time::timeout(Duration::from_millis(1500), page(phone, Some(pid))).await
                {
                    answered.get_or_insert(ms(start));
                    had = find(&elements, name).ok().map(|_| ms(start));
                }
                if front.is_none() && ax::front_app(phone.eyes()).await.ok().map(|app| app.pid) == Some(pid) {
                    front = Some(ms(start));
                }
            }
            let told = |time: Option<f64>| time.map_or("never".to_owned(), |time| format!("{time:.0} ms"));
            format!("asked in {asked:.0} ms, answers itself after {}, has {name:?} after {}, in front after {}, {tries} rounds", told(answered), told(had), told(front))
        }
        // soon:<bundle> <name>: opens the app and presses <name> as soon as the app itself has it, whatever iOS says is in front
        "soon" => {
            let (bundle, name) = rest.split_once(' ').ok_or("soon:bundle name")?;
            let pid = phone.open(bundle, None).await?;
            let mut before = Vec::new();
            while ms(start) < 4000.0 && find(&before, name).is_err() {
                before = page(phone, Some(pid)).await.unwrap_or_default();
            }
            let (target, had) = (find(&before, name)?, ms(start));
            let mut pressed = Vec::new();
            while pressed.len() < 4 {
                let did = ax::act(phone.eyes(), target.object, Act::Press).await?;
                pressed.push(format!("{did} at {:.0}", ms(start)));
                let until = ms(start) + 500.0;
                while ms(start) < until {
                    let now = page(phone, Some(pid)).await?;
                    if labels(&now) != labels(&before) {
                        let changed = ms(start);
                        while ms(start) < 4000.0 && ax::front_app(phone.eyes()).await?.pid != pid {}
                        return Ok(format!("had it after {had:.0} ms, pressed {pressed:?}, page changed after {changed:.0} ms, in front after {:.0} ms", ms(start)));
                    }
                }
            }
            format!("had it after {had:.0} ms, pressed {pressed:?}, the page never changed")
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
        // finger:flick or finger:slide, with " up" for the other way: how far the page has gone when the finger is off it and when it rests
        "finger" => {
            let (how, direction) = if let Some(how) = rest.strip_suffix(" up") { (how, Direction::Up) } else { (rest, Direction::Down) };
            let before = freefall::agent::read(phone, "", &Screen::default()).await?;
            let (from, to) = freefall::watch::finger(&before, direction);
            let start = Instant::now();
            match how {
                "flick" => phone.drag(from, to, Duration::from_millis(220)).await?,
                "slide" => phone.slide(from, to).await?,
                _ => return Err("flick or slide?".into()),
            }
            let took = ms(start);
            tokio::time::sleep(Duration::from_millis(1800)).await;
            let after = freefall::agent::read(phone, "", &before).await?;
            format!("finger {:.0} points in {took:.0} ms, page {}", (from.y - to.y) * before.frame.height, went(&before, &after))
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
        // how long each part of one reading takes, without waiting for anything first
        "race" => {
            let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() % 1_000_000);
            println!("   asked at {:?}", now());
            phone.open(rest, None).await?;
            for _ in 0..12 {
                tokio::time::sleep(Duration::from_millis(400)).await;
                let start = Instant::now();
                let root = ax::front_app(phone.eyes()).await?;
                let front = ms(start);
                let elements = ax::walk(phone.eyes(), root).await.map(|e| e.len());
                println!("   pid {} front {front:.0} ms, walk {:.0} ms, {elements:?} at {:?}", root.pid, ms(start) - front, now());
            }
            "ok".into()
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
        // burst:12345: these keys as fast as `unlock` presses them; never six of them on a passcode page
        "burst" => {
            if rest.chars().count() > 5 {
                return Err("that could count as a try".into());
            }
            let elements = page(phone, None).await?;
            let start = Instant::now();
            for digit in rest.chars() {
                ax::act(phone.eyes(), find(&elements, &digit.to_string())?.object, Act::Press).await?;
            }
            format!("in {:.0} ms", ms(start))
        }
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
        // calm:<on|off>: less motion in every app
        "calm" => {
            phone.perform(&Command::Look(freefall::core::command::Look::LessMotion, rest == "on")).await?;
            format!("in {:.0} ms", ms(start))
        }
        // pushes:<times>,<name>,<heading>: opens a row of Ayarlar and goes back, and tells when the new heading is there and when the page holds still
        "pushes" => {
            let parts: Vec<&str> = rest.split(',').collect();
            let &[times, name, heading] = parts.as_slice() else { return Err("pushes:times,name,heading".into()) };
            let mut told = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for _ in 0..times.parse()? {
                for (at, (press, wait)) in [(name, heading), ("BackButton", name)].into_iter().enumerate() {
                    let before = page(phone, None).await?;
                    let target = find(&before, press)?;
                    let start = Instant::now();
                    ax::act(phone.eyes(), target.object, Act::Press).await?;
                    let (mut there, mut last) = (None, Vec::new());
                    while ms(start) < 3000.0 {
                        let Ok(now) = page(phone, None).await else { continue };
                        let is_new = find(&now, wait).is_ok_and(|item| !before.iter().any(|old| old.object == item.object));
                        if is_new && there.is_none() {
                            there = Some(ms(start));
                        }
                        if is_new && labels(&now) == labels(&last) {
                            break;
                        }
                        last = now;
                    }
                    told[at * 2].push(there.unwrap_or(9999.0) as u64);
                    told[at * 2 + 1].push(ms(start) as u64);
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
            told.iter_mut().for_each(|times| times.sort_unstable());
            format!("in: there {:?}, still {:?}; back: there {:?}, still {:?}", told[0], told[1], told[2], told[3])
        }
        // reach:<link> <name>: when a page behind a link has something, asked of its own process and as soon as it is in front
        "reach" => {
            let (link, name) = rest.split_once(' ').ok_or("reach:link name")?;
            let pid = phone.open("com.apple.Preferences", Some(link)).await?;
            let asked = ms(start);
            let (mut own, mut front) = (None, None);
            while ms(start) < 4000.0 && (own.is_none() || front.is_none()) {
                if own.is_none() && tokio::time::timeout(Duration::from_millis(1500), page(phone, Some(pid))).await.is_ok_and(|page| page.is_ok_and(|page| find(&page, name).is_ok())) {
                    own = Some(ms(start) as u64);
                }
                if ax::front_app(phone.eyes()).await.ok().map(|app| app.pid) == Some(pid) && page(phone, None).await.is_ok_and(|page| find(&page, name).is_ok()) {
                    front = Some(ms(start) as u64);
                }
            }
            format!("asked in {asked:.0} ms, {name} by itself after {own:?}, in front after {front:?}")
        }
        // drag:<x1>,<y1>,<x2>,<y2>,<ms>: a finger that moves, in thousandths of the screen
        "drag" => {
            let numbers: Vec<u32> = rest.split(',').map(str::parse).collect::<Result<_, _>>()?;
            let &[x1, y1, x2, y2, time] = numbers.as_slice() else { return Err("drag:x1,y1,x2,y2,ms".into()) };
            let spot = |x: u32, y: u32| Spot { x: f64::from(x) / 1000.0, y: f64::from(y) / 1000.0 };
            phone.drag(spot(x1, y1), spot(x2, y2), Duration::from_millis(time.into())).await?;
            "moved".into()
        }
        "set" => {
            let (name, text) = rest.split_once('=').ok_or("set:name=text")?;
            let before = page(phone, None).await?;
            let target = find(&before, name)?;
            let start = Instant::now();
            ax::set_value(phone.eyes(), target.object, text).await?;
            format!("done in {:.0} ms, {}", ms(start), settled(phone, &before, start).await?)
        }
        // behind:<n>[:press:<name>]: the nth app opened here, while another one is in front
        "behind" => {
            let (n, press) = rest.split_once(':').map_or((rest, None), |(n, press)| (n, Some(press)));
            let pid = *opened.get(n.parse::<usize>()?).ok_or("not opened")?;
            let elements = tokio::time::timeout(Duration::from_secs(3), page(phone, Some(pid))).await.map_err(|_| "no answer in 3 s")??;
            let read = ms(start);
            let Some(name) = press else { return Ok(format!("{} elements in {read:.0} ms", elements.len())) };
            let target = find(&elements, name)?;
            let start = Instant::now();
            let did = ax::act(phone.eyes(), target.object, Act::Press).await?;
            tokio::time::sleep(Duration::from_millis(700)).await;
            let after = page(phone, Some(pid)).await?;
            format!("read in {read:.0} ms, pressed ({did}) in {:.0} ms, page changed: {}", ms(start) - 700.0, labels(&after) != labels(&elements))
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
        // blur:<file>: how the screen is laid out, too small for anybody to read anything on it
        "blur" => {
            let small = image::load_from_memory(&phone.picture().await?)?.resize_exact(44, 96, image::imageops::FilterType::Triangle);
            small.resize_exact(264, 576, image::imageops::FilterType::Nearest).save(rest)?;
            format!("in {:.0} ms", ms(start))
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
        other => return Err(format!("unknown step {other}").into()),
    })
}
