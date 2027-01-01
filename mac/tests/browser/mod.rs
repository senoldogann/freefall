//! A phone made of a browser: Safari shows real pages (`page.mjs`), and the agent reads and presses them through the same trait as on the iPhone. Beside Safari
//! there is a home screen, and the other apps are those of the simulated phone (`crate::phone`).
//!
//! What iOS says of a page is worked out from WebKit's source and from what was measured of Safari (research_notes/2026-12-29-safari-address.md) and seen of it in a simulator
//! (`tests/real_ios.rs`). The size of the keyboard is a guess.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use freefall::ax::{AxError, Data, Element, ObjectRef, Request, Response, Translator, traits};
use freefall::core::catalog::App;
use freefall::core::command::Command;
use freefall::core::conceal;
use freefall::core::layout::Installed;
use freefall::phone::{PhoneError, Spot};
use freefall::ports::Device;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

use crate::phone::{Fate, HOME, SimulatedPhone, World, catalog};
use calendar::{Calendar, Closes, Pressed};

mod calendar;

pub const SAFARI: &str = "com.apple.mobilesafari";

/// The screen of an iPhone 17 Pro Max, and where the page begins and ends on it.
const WIDTH: f64 = 440.0;
const HEIGHT: f64 = 956.0;
const PAGE_TOP: f64 = 62.0;
const BAR_TOP: f64 = 858.0;
const KEYBOARD_TOP: f64 = 620.0;

/// A process number that no app of the simulated phone has.
const PID: i64 = 501;
const ROOT: u64 = 1;

// What is not of the page has a number below all of the page's.
const BACK: u64 = 2;
const FORWARD: u64 = 3;
const ADDRESS: u64 = 4;
const PAGE_MENU: u64 = 5;
const RELOAD: u64 = 6;
const PREVIOUS: u64 = 7;
const NEXT: u64 = 8;
const DONE: u64 = 9;
const KEYBOARD: u64 = 10;
const RETURN: u64 = 11;
const ALERT: u64 = 12;
const CANCEL: u64 = 13;
const OK: u64 = 14;
const STOP: u64 = 15;
const SMALL_BAR: u64 = 16;
const ITS_NAME: u64 = 17;
/// The choices of a list that was opened, and the icons of the home screen.
const CHOICES: u64 = 100;
const ICONS: u64 = 500;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How far the browser reaches.
#[allow(dead_code, reason = "the phone without a model stays at home")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Net {
    /// Nothing but the pages of the folder.
    Home,
    /// Pages of others, too.
    World,
}

/// The program that holds the page.
struct Page {
    _program: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
}

impl Page {
    async fn start(folder: &Path, net: Net) -> Result<(Self, String), String> {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/browser/page.mjs");
        let mut program = tokio::process::Command::new("node")
            .arg(script)
            .arg(folder)
            .args((net == Net::World).then_some("world"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("Node cannot be started ({error}), and without it there is no browser"))?;
        let (Some(input), Some(output)) = (program.stdin.take(), program.stdout.take()) else { return Err("Node has no pipes".into()) };
        let mut page = Self { _program: program, input, output: BufReader::new(output).lines() };
        let hello = page.answer().await?;
        let engine = hello["engine"].as_str().ok_or("the browser did not say what it is")?.to_owned();
        Ok((page, engine))
    }

    async fn answer(&mut self) -> Result<Value, String> {
        let line = self.output.next_line().await.map_err(|error| error.to_string())?.ok_or("the browser program ended")?;
        let answer: Value = serde_json::from_str(&line).map_err(|error| format!("{error}: {line}"))?;
        match answer["error"].as_str() {
            Some(error) => Err(error.to_owned()),
            None => Ok(answer),
        }
    }

    async fn ask(&mut self, question: Value) -> Result<Value, String> {
        self.input.write_all(format!("{question}\n").as_bytes()).await.map_err(|error| error.to_string())?;
        self.answer().await
    }
}

/// So many choices are seen at once.
const MENU: usize = 11;
const MENU_TOP: f64 = BAR_TOP - 50.0 * MENU as f64;

/// A list that is open lies over everything else, and opens where its choice is.
#[derive(Clone)]
struct Choices {
    /// The number of the list on the page.
    list: u64,
    all: Vec<Value>,
    /// The first that can be seen.
    first: usize,
}

impl Choices {
    fn new(list: u64, all: Vec<Value>) -> Self {
        let chosen = all.iter().position(|choice| choice["selected"] == true).unwrap_or_default();
        let first = chosen.saturating_sub(MENU / 2).min(all.len().saturating_sub(MENU));
        Self { list, all, first }
    }

    fn seen(&self) -> impl Iterator<Item = (usize, &Value)> {
        self.all.iter().enumerate().skip(self.first).take(MENU)
    }

    /// Which one a finger chooses that is lifted there. A list that is longer than the screen moves under it instead.
    fn under(&self, y: f64) -> Option<u64> {
        let at = ((y - MENU_TOP) / 50.0) as usize;
        (y >= MENU_TOP && self.all.len() <= MENU && at < self.all.len()).then_some(CHOICES + at as u64)
    }

    /// False if it was at its end.
    fn scroll(&mut self, screens: i64) -> bool {
        let last = self.all.len().saturating_sub(MENU);
        let first = self.first.saturating_add_signed(screens as isize * (MENU as isize - 1)).min(last);
        std::mem::replace(&mut self.first, first) != first
    }
}

#[derive(Default)]
struct State {
    front: String,
    /// What was read last, by number, and in reading order.
    shown: Vec<Element>,
    /// And all of the page of the web, also what cannot be seen.
    page: Vec<Element>,
    /// From where to where it goes: "The size of the web area should be the content size, not the clipped size." (WebKit, `AccessibilityRenderObject::boundingBoxRect`)
    whole: freefall::ax::Rect,
    /// Something was done since.
    is_old: bool,
    url: String,
    title: String,
    loads: u64,
    /// How often the page was pushed on by a screen.
    pushes: u64,
    choices: Option<Choices>,
    calendar: Option<Calendar>,
    is_menu_open: bool,
    /// The list has just closed. A phone that has much to do tells the page once more without the bars of Safari then (a simulator beside a build, 2026-12-31).
    is_bare: bool,
    /// A finger has moved the page down, and Safari shows nothing but the address since, as a button. A touch at the top only makes its bars large again (a simulator, 2026-12-31).
    is_small: bool,
    /// What stands in the address field while the cursor is in it.
    address: Option<String>,
    /// The field of the page that has the cursor.
    focused: Option<u64>,
    /// So long the way to the phone and back takes, as over a line: ANSWER_MS=40. Otherwise only as long as the browser.
    lag: Duration,
    coming: Option<Coming>,
    /// How long the next page takes to come.
    next: Option<Duration>,
    /// So long the page before stays, and so long nothing of the next one is there, once something on this one is pressed.
    slow: Option<(Duration, Duration)>,
    /// Some pages wait for a picture that never comes, and Safari shows its cross all the time.
    is_never_done: bool,
    leaving: Option<Leaving>,
    /// The page has so much on it that nobody is told all of it in time, and then the reader is gone until a new one is asked for.
    is_too_large: bool,
    is_reader_gone: bool,
}

/// What a link leads to is not there at once: the page before stays, and then there is nothing but the name of the new one for a while. All that time Safari shows its cross (a simulator with a slow
/// server, 2026-12-31).
struct Leaving {
    old: Vec<Element>,
    until: tokio::time::Instant,
    empty_until: tokio::time::Instant,
}

/// How a page comes that was opened, seen on the phone on 2026-12-31: for half a second or two there is nothing of it, and one that was open already is there with other numbers until it
/// has been loaded anew. Here that happens at the worst moment, when all of it is asked for the first time.
#[derive(Clone, Copy)]
struct Coming {
    until: tokio::time::Instant,
    is_as_before: bool,
}

/// What the numbers of a page are away from those it has once it was loaded anew.
const BEFORE: u64 = 1 << 40;

pub struct Shared {
    page: tokio::sync::Mutex<Page>,
    state: Mutex<State>,
}

pub struct Eyes {
    shared: Arc<Shared>,
    others: Arc<SimulatedPhone>,
    questions: AtomicUsize,
}

pub struct BrowserPhone {
    eyes: Eyes,
    /// The apps that are not Safari. The same phone as the eyes look at, which shares what it shows.
    others: SimulatedPhone,
    secrets: Mutex<conceal::Secrets>,
    pub engine: String,
}

/// Where one is, for whoever tells why something stopped.
#[derive(Debug)]
pub struct Whereabouts {
    pub url: String,
    pub title: String,
    /// How many pages were loaded.
    pub loads: u64,
    #[allow(dead_code, reason = "the tasks of the benchmark do not count them")]
    pub pushes: u64,
    /// How many questions about its screen the phone was asked.
    #[allow(dead_code, reason = "the tasks of the benchmark do not count them")]
    pub questions: usize,
}

fn reference(id: u64, is_app: bool) -> Data {
    Data::Object {
        class: "AXPTranslationObject".into(),
        fields: HashMap::from([("pid".into(), Data::Int(PID.into())), ("objectID".into(), Data::Int(id.into())), ("isApplicationElement".into(), Data::Bool(is_app))]),
    }
}

/// One thing in the answer about a whole page.
fn built(object: Data, told: &[(i128, Data)], children: Vec<Data>) -> Data {
    let key = |name: &str| Data::Text(format!("UIAccessibilitySnapshotKey{name}"));
    let told = told.iter().map(|(number, value)| (Data::Int(*number), value.clone())).collect();
    Data::Map(vec![(key("Element"), object), (key("ChildrenCount"), Data::Int(children.len() as i128)), (key("Children"), Data::List(children)), (key("Attributes"), Data::Map(told))])
}

fn object(id: u64) -> ObjectRef {
    ObjectRef { pid: PID, id, is_app: id == ROOT }
}

/// The numbers of a page are larger than all others.
fn is_of_the_page(id: u64) -> bool {
    id > 2 * ICONS
}

/// One thing that is not of the page, or of the page once its frame is on the screen.
fn element(id: u64, kind: i64, traits: u64, label: &str, value: &str, [x, y, width, height]: [f64; 4]) -> Element {
    Element { label: label.into(), value: value.into(), kind, traits, frame: freefall::ax::Rect { x, y, width, height }, ..freefall::ax::blank(object(id)) }
}

/// `XCUIElementType` numbers. What a text or a link is, iOS says by its traits.
fn kind(named: &str) -> i64 {
    match named {
        "button" => 9,
        "search" => 45,
        "field" => 49,
        "password" => 50,
        "tab" => 80,
        _ => 0,
    }
}

fn traits_of(named: &Value) -> u64 {
    let of = |name: &str| match name {
        "button" => traits::BUTTON,
        "link" => traits::LINK,
        "image" => traits::IMAGE,
        "selected" => traits::SELECTED,
        "editing" => traits::EDITING,
        "text" => traits::TEXT,
        "disabled" => traits::DISABLED,
        "search" => traits::SEARCH_FIELD | traits::TEXT_FIELD,
        "adjustable" => traits::ADJUSTABLE,
        "header" => traits::HEADER,
        "entry" => traits::TEXT_FIELD,
        "toggle" => traits::SWITCH,
        "radio" => traits::RADIO,
        "popup" => traits::POPUP,
        _ => 0,
    };
    named.as_array().into_iter().flatten().filter_map(Value::as_str).fold(traits::WEB | traits::SCROLLABLE | traits::TEXT_OPERATIONS, |all, name| all | of(name))
}

/// What stands on the page, and whether it can be seen.
fn of_page(items: &Value) -> Vec<(Element, bool)> {
    let text = |item: &Value, name: &str| item[name].as_str().unwrap_or_default().to_owned();
    items.as_array().into_iter().flatten()
        .map(|item| {
            let side = |at: usize| item["frame"][at].as_f64().unwrap_or_default();
            let id = item["id"].as_u64().unwrap_or_default();
            let mut element = element(id, kind(item["kind"].as_str().unwrap_or_default()), traits_of(&item["traits"]), &text(item, "label"), &text(item, "value"), [side(0), side(1) + PAGE_TOP, side(2), side(3)]);
            element.placeholder = text(item, "placeholder");
            element.is_focused = item["focused"] == true;
            (element, item["inSight"] == true)
        })
        .collect()
}

/// As Safari writes it: the host alone, and whether the line to it is secure.
fn shown_address(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return String::new() };
    let host = rest.split(['/', ':', '?']).next().unwrap_or_default();
    let open = if scheme == "http" { "Not Secure, " } else { "" };
    format!("{open}\u{200e}{host}")
}

fn keyboard(return_key: &str) -> Vec<Element> {
    let button = |id, label: &str, x| element(id, 9, traits::BUTTON, label, "", [x, KEYBOARD_TOP - 44.0, 80.0, 44.0]);
    let mut enter = element(RETURN, 20, 0, return_key, "", [330.0, 850.0, 100.0, 48.0]);
    enter.identifier = return_key.into();
    vec![
        button(PREVIOUS, "Previous", 10.0),
        button(NEXT, "Next", 100.0),
        button(DONE, "Done", 350.0),
        element(KEYBOARD, 19, 0, "", "", [0.0, KEYBOARD_TOP, WIDTH, HEIGHT - KEYBOARD_TOP]),
        enter,
    ]
}

impl State {
    fn leaves(&mut self, mut old: Vec<Element>) {
        let Some((stays, is_empty)) = self.slow.take() else { return };
        for stop in old.iter_mut().filter(|element| element.object.id == STOP) {
            (stop.label, stop.identifier) = ("Close".into(), "StopButton".into());
        }
        let until = tokio::time::Instant::now() + stays;
        self.leaving = Some(Leaving { old, until, empty_until: until + is_empty });
    }
}

fn icons() -> Vec<Element> {
    let names = catalog().names();
    let icon = |(at, name): (usize, &String)| element(ICONS + at as u64, 44, traits::BUTTON, name, "", [20.0 + 105.0 * (at % 4) as f64, 90.0 + 110.0 * (at / 4) as f64, 80.0, 90.0]);
    names.iter().enumerate().map(icon).collect()
}

impl Eyes {
    async fn ask_page(&self, question: Value) -> Result<Value, AxError> {
        self.shared.page.lock().await.ask(question).await.map_err(|error| AxError::Bridge(format!("the browser: {error}")))
    }

    /// Reads what is there now.
    async fn read(&self) -> Result<(), AxError> {
        let (front, choices, is_menu_open, address) = {
            let state = lock(&self.shared.state);
            (state.front.clone(), state.choices.clone(), state.is_menu_open, state.address.clone())
        };
        if front == HOME {
            let mut state = lock(&self.shared.state);
            (state.shown, state.is_old) = (icons(), false);
            return Ok(());
        }
        let mut read = self.ask_page(json!({ "do": "read" })).await?;
        let mut state = lock(&self.shared.state);
        let now = tokio::time::Instant::now();
        if let Some(leaving) = state.leaving.as_ref().filter(|leaving| now < leaving.until) {
            state.shown = leaving.old.clone();
            return Ok(());
        }
        let has_only_its_name = state.leaving.take_if(|leaving| now >= leaving.empty_until).is_none() && state.leaving.is_some();
        let coming = state.coming;
        let is_empty = has_only_its_name || coming.is_some_and(|coming| now < coming.until);
        if let Some(items) = read["items"].as_array_mut() {
            items.retain(|_| !is_empty);
            for item in items.iter_mut().filter(|_| coming.is_some_and(|coming| coming.is_as_before)) {
                item["id"] = json!(item["id"].as_u64().unwrap_or_default() + BEFORE);
            }
        }
        state.url = read["url"].as_str().unwrap_or_default().to_owned();
        state.title = read["title"].as_str().unwrap_or(&state.title).to_owned();
        let loads = read["loads"].as_u64().unwrap_or_default();
        state.is_small &= loads == state.loads;
        state.loads = loads;
        state.is_old = false;
        if let Some(message) = read["dialog"]["message"].as_str() {
            let mut shown = vec![element(ALERT, 48, traits::TEXT, message, "", [40.0, 380.0, 360.0, 60.0])];
            if read["dialog"]["isQuestion"] == true {
                shown.push(element(CANCEL, 9, traits::BUTTON, "Cancel", "", [40.0, 470.0, 170.0, 44.0]));
            }
            shown.push(element(OK, 9, traits::BUTTON, "OK", "", [230.0, 470.0, 170.0, 44.0]));
            state.shown = shown;
            return Ok(());
        }
        if let Some(calendar) = state.calendar.as_ref().filter(|calendar| calendar.is_there()) {
            // it lies over everything else
            state.shown = calendar.elements();
            state.page = Vec::new();
            return Ok(());
        }
        let all = of_page(&read["items"]);
        let mut shown: Vec<Element> = all.iter().filter(|(_, is_seen)| *is_seen).map(|(element, _)| element.clone()).collect();
        if has_only_its_name {
            shown.push(element(ITS_NAME, 0, traits::WEB | traits::SCROLLABLE, &state.title, "", [0.0, PAGE_TOP, WIDTH, BAR_TOP - PAGE_TOP]));
        }
        state.page = all.into_iter().map(|(element, _)| element).collect();
        let side = |at: usize| read["whole"][at].as_f64().unwrap_or_default();
        state.whole = freefall::ax::Rect { x: side(0), y: side(1) + PAGE_TOP, width: side(2), height: side(3) };
        let key = read["key"].as_str().filter(|_| address.is_none());
        state.focused = key.and_then(|_| shown.iter().find(|element| element.is_focused).map(|element| element.object.id)).or(state.focused.filter(|_| key.is_some()));
        if let Some(choices) = &choices {
            shown = choices.seen().map(|(at, choice)| {
                let state = if choice["selected"] == true { traits::SELECTED } else { 0 } | if choice["disabled"] == true { traits::DISABLED } else { 0 };
                element(CHOICES + at as u64, 9, traits::BUTTON | state, choice["label"].as_str().unwrap_or_default(), "", [60.0, MENU_TOP + 50.0 * (at - choices.first) as f64, 320.0, 44.0])
            }).collect();
        }
        if let Some(key) = address.as_ref().map(|_| "go").or(key) {
            // the page under the keyboard cannot be seen
            shown.retain(|element| element.frame.center().1 < KEYBOARD_TOP - 44.0);
            if let Some(address) = &address {
                let mut field = element(ADDRESS, 49, traits::TEXT_FIELD, "Address", address, [20.0, KEYBOARD_TOP - 100.0, 400.0, 44.0]);
                field.is_focused = true;
                shown.push(field);
            }
            // Safari shows no address while the keyboard is up
            shown.extend(keyboard(key));
        } else if state.is_small {
            shown.push(element(SMALL_BAR, 9, traits::BUTTON, "Address", &shown_address(&state.url), [170.0, HEIGHT - 40.0, 100.0, 20.0]));
        } else if !std::mem::take(&mut state.is_bare) {
            let button = |id, label: &str, x| element(id, 9, traits::BUTTON, label, "", [x, BAR_TOP + 16.0, 48.0, 48.0]);
            let mut field = element(ADDRESS, 49, traits::TEXT_FIELD, "Address", &shown_address(&state.url), [112.0, BAR_TOP + 30.0, 210.0, 20.0]);
            field.identifier = "TabBarItemTitle".into();
            // a cross as long as the page is on its way, and the arrow that loads it anew after that, by the names of Apple's symbols
            let is_on_its_way = is_empty || state.is_never_done;
            let mut stop = button(STOP, if is_on_its_way { "Close" } else { "refresh" }, 330.0);
            stop.identifier = if is_on_its_way { "StopButton" } else { "ReloadButton" }.into();
            let mut back = button(BACK, "Back", 12.0);
            back.identifier = "BackButton".into();
            back.traits |= if read["isFirst"] == true { traits::DISABLED } else { 0 };
            shown.extend([back, button(FORWARD, "Forward", 62.0), field, stop, button(PAGE_MENU, "Page Menu", 384.0)]);
            if is_menu_open {
                shown.push(element(RELOAD, 9, traits::BUTTON, "Reload", "", [200.0, 810.0, 220.0, 44.0]));
            }
        }
        state.shown = shown;
        Ok(())
    }

    /// Does what a press on this does. `None` if it is not there any more.
    async fn press(&self, id: u64) -> Result<Option<bool>, AxError> {
        if lock(&self.shared.state).front == HOME {
            let at = usize::try_from(id - ICONS).unwrap_or_default();
            let Some(app) = catalog().names().get(at).and_then(|name| catalog().find(name).cloned()) else { return Ok(None) };
            self.front(&app.bundle_id);
            return Ok(Some(true));
        }
        let choices = {
            let mut state = lock(&self.shared.state);
            state.is_old = true;
            if id != PAGE_MENU && id != ADDRESS {
                state.is_menu_open = false;
            }
            state.choices.take()
        };
        let answer = match id {
            BACK => self.ask_page(json!({ "do": "back" })).await?["moved"].clone(),
            FORWARD => self.ask_page(json!({ "do": "forward" })).await?["moved"].clone(),
            RELOAD | STOP => self.ask_page(json!({ "do": "reload" })).await?["moved"].clone(),
            CANCEL | OK => self.ask_page(json!({ "do": "dialog", "accept": id == OK })).await?["moved"].clone(),
            PAGE_MENU => {
                let mut state = lock(&self.shared.state);
                state.is_menu_open = !state.is_menu_open;
                Value::Null
            }
            ADDRESS => self.open_address().await?,
            SMALL_BAR => {
                lock(&self.shared.state).is_small = false;
                Value::Null
            }
            DONE => {
                lock(&self.shared.state).address = None;
                self.ask_page(json!({ "do": "blur" })).await?["moved"].clone()
            }
            RETURN => {
                self.enter().await?;
                Value::Null
            }
            PREVIOUS | NEXT | KEYBOARD | ALERT => Value::Bool(false),
            id if (calendar::START..calendar::END).contains(&id) => {
                let Some(mut calendar) = lock(&self.shared.state).calendar.take() else { return Ok(None) };
                let stays = match calendar.press(id) {
                    Pressed::NotThere => return Ok(None),
                    Pressed::Closes => false,
                    Pressed::Stays => true,
                    Pressed::Writes(value) => self.write(calendar.field, &value).await?,
                };
                lock(&self.shared.state).calendar = stays.then_some(calendar);
                Value::Null
            }
            id if (CHOICES..ICONS).contains(&id) => {
                let Some(Choices { list, .. }) = choices else { return Ok(None) };
                lock(&self.shared.state).is_bare = true;
                self.ask_page(json!({ "do": "choose", "id": list, "index": id - CHOICES })).await?["moved"].clone()
            }
            id => {
                lock(&self.shared.state).address = None;
                let old = lock(&self.shared.state).shown.clone();
                let answer = self.ask_page(json!({ "do": "press", "id": id })).await?;
                lock(&self.shared.state).leaves(old);
                // iOS says yes to a press on what the page has written anew since, and nothing happens
                if answer["gone"] == true {
                    return Ok(Some(true));
                }
                if answer["bar"] == true {
                    self.open_address().await?;
                }
                if let Some(choices) = answer["picker"].as_array() {
                    lock(&self.shared.state).choices = Some(Choices::new(id, choices.clone()));
                }
                if let (Some(kind), Some(value)) = (answer["calendar"]["kind"].as_str(), answer["calendar"]["value"].as_str()) {
                    let closes = answer["calendar"]["late"].as_u64().map_or(Closes::ByButtons, |ms| Closes::Around { all_from: tokio::time::Instant::now() + Duration::from_millis(ms) });
                    let calendar = Calendar::open(id, kind, value, closes);
                    let stays = !value.is_empty() || self.write(id, &calendar.value()).await?;
                    lock(&self.shared.state).calendar = stays.then_some(calendar);
                }
                Value::Null
            }
        };
        Ok(Some(answer.as_bool().unwrap_or(true)))
    }

    async fn open_address(&self) -> Result<Value, AxError> {
        self.ask_page(json!({ "do": "blur" })).await?;
        let mut state = lock(&self.shared.state);
        state.address = Some(state.address.clone().unwrap_or_else(|| state.url.clone()));
        Ok(Value::Null)
    }

    /// Into a field for a day or a time. False if that field is not there any more, and with it the calendar.
    async fn write(&self, field: u64, value: &str) -> Result<bool, AxError> {
        Ok(self.ask_page(json!({ "do": "write", "id": field, "value": value })).await?["gone"] != true)
    }

    async fn enter(&self) -> Result<(), AxError> {
        let address = {
            let mut state = lock(&self.shared.state);
            state.is_old = true;
            state.address.take()
        };
        match address {
            Some(address) => drop(self.ask_page(json!({ "do": "go", "url": address })).await?),
            None => drop(self.ask_page(json!({ "do": "enter" })).await?),
        }
        Ok(())
    }

    /// Another app comes to the front.
    fn front(&self, bundle_id: &str) {
        let mut state = lock(&self.shared.state);
        state.front = bundle_id.to_owned();
        (state.is_old, state.choices, state.calendar, state.is_menu_open, state.address) = (true, None, None, false, None);
    }

    /// Every question to the phone and every finger is on the way for so long.
    async fn travel(&self) {
        let lag = lock(&self.shared.state).lag;
        if !lag.is_zero() {
            tokio::time::sleep(lag).await;
        }
    }

    fn is_elsewhere(&self) -> bool {
        ![SAFARI, HOME].contains(&lock(&self.shared.state).front.as_str())
    }
}

impl Translator for Eyes {
    async fn ask(&self, request: Request) -> Result<Response, AxError> {
        self.questions.fetch_add(1, Ordering::Relaxed);
        self.travel().await;
        if self.is_elsewhere() {
            return self.others.eyes().ask(request).await;
        }
        {
            let mut state = lock(&self.shared.state);
            state.is_reader_gone |= state.is_too_large && request.attribute == 52 && request.object.is_some_and(|object| object.pid != PID);
            if state.is_reader_gone {
                return Err(AxError::Closed);
            }
        }
        let answer = |error: i64, result: Data| Ok(Response { kind: request.kind, notification: 0, error, result });
        let id = request.object.map(|object| object.id);
        match (request.kind, id) {
            // only one app is told of, so whoever asks for one by its process means that one
            (1 | 4, _) => answer(0, reference(ROOT, true)),
            // how all of it is built: the app has the page in it, which belongs to another process and is asked for once more
            (2, _) if request.attribute == 52 && request.object.is_some_and(|object| object.pid == PID) => answer(0, built(reference(ROOT, true), &[], vec![built(Data::Object { class: "AXPTranslationObject".into(), fields: HashMap::from([
                ("pid".into(), Data::Int((PID + 1).into())), ("objectID".into(), Data::Int(ROOT.into())), ("isApplicationElement".into(), Data::Bool(false)),
            ]) }, &[], Vec::new())])),
            (2, _) if request.attribute == 52 => {
                if let Some(coming) = &mut lock(&self.shared.state).coming {
                    coming.is_as_before = false;
                }
                self.read().await?;
                let page = lock(&self.shared.state).page.iter().map(|element| {
                    let freefall::ax::Rect { x, y, width, height } = element.frame;
                    let told = [(2001, Data::Text(element.label.clone())), (2006, Data::Text(element.value.clone())), (2004, Data::Int(element.traits.into())), (2003, Data::Rect(x, y, width, height))];
                    built(reference(element.object.id, false), &told, Vec::new())
                }).collect();
                let freefall::ax::Rect { x, y, width, height } = lock(&self.shared.state).whole;
                answer(0, built(reference(ROOT, false), &[(2003, Data::Rect(x, y, width, height))], page))
            }
            (2, _) => answer(0, Data::Text(lock(&self.shared.state).front.clone())),
            (5, Some(id)) => {
                if id == ROOT || lock(&self.shared.state).is_old {
                    self.read().await?;
                }
                let state = lock(&self.shared.state);
                let fields: Vec<(i128, Data)> = if id == ROOT {
                    let name = if state.front == HOME { "Home" } else { "Safari" };
                    let children = state.shown.iter().map(|element| reference(element.object.id, false)).collect();
                    vec![(33, Data::Text(name.into())), (21, Data::Rect(0.0, 0.0, WIDTH, HEIGHT)), (61, Data::Int(2)), (9, Data::List(children))]
                } else {
                    let known = state.shown.iter().chain(&state.page).find(|element| element.object.id == id).cloned();
                    // of what a page has written anew since iOS tells nothing, and calls that no error
                    let Some(element) = known.or_else(|| is_of_the_page(id).then(|| element(id, 0, 0, "", "", [0.0; 4]))) else { return answer(1, Data::Null) };
                    let frame = element.frame;
                    vec![
                        (33, Data::Text(element.label.clone())), (53, Data::Text(element.value.clone())), (42, Data::Text(element.placeholder.clone())),
                        (25, Data::Text(element.identifier.clone())), (28, Data::Bool(element.is_focused)), (61, Data::Int(element.kind.into())), (77, Data::Int(element.traits.into())),
                        (21, Data::Rect(frame.x, frame.y, frame.width, frame.height)),
                    ]
                };
                answer(0, Data::Map(fields.into_iter().map(|(name, value)| (Data::Int(name), value)).collect()))
            }
            (7, Some(id)) => {
                let did = match request.action {
                    // decrement, increment, press, page down, scroll to visible, page up
                    1 | 3 => {
                        lock(&self.shared.state).is_old = true;
                        let by = if request.action == 3 { 1 } else { -1 };
                        let turned = lock(&self.shared.state).calendar.as_mut().map(|calendar| (calendar.field, calendar.turn(id, by)));
                        match turned {
                            Some((_, None)) => None,
                            Some((field, Some(value))) => {
                                if !self.write(field, &value).await? {
                                    lock(&self.shared.state).calendar = None;
                                }
                                Some(true)
                            }
                            None => (self.ask_page(json!({ "do": "step", "id": id, "by": by })).await?["gone"] != true).then_some(true),
                        }
                    }
                    5 => self.press(id).await?,
                    6 | 12 => {
                        let screens = if request.action == 6 { 1 } else { -1 };
                        let in_list = {
                            let mut state = lock(&self.shared.state);
                            state.is_old = true;
                            state.pushes += 1;
                            state.choices.as_mut().map(|choices| choices.scroll(screens))
                        };
                        let id = (id > ICONS).then_some(id);
                        match in_list {
                            Some(moved) => Some(moved),
                            None => Some(self.ask_page(json!({ "do": "scroll", "id": id, "screens": screens })).await?["moved"] == true),
                        }
                    }
                    11 => {
                        lock(&self.shared.state).is_old = true;
                        Some(self.ask_page(json!({ "do": "show", "id": id })).await?["gone"] != true)
                    }
                    _ => Some(false),
                };
                did.map_or_else(|| answer(1, Data::Null), |did| answer(0, Data::Bool(did)))
            }
            _ => answer(1, Data::Null),
        }
    }
}

fn broken(error: AxError) -> PhoneError {
    PhoneError::Ax(error)
}

impl BrowserPhone {
    /// A phone whose Safari shows the pages of `folder`, open at `start`, with Safari in front. It says in one sentence why not, if there is no browser.
    pub async fn open_at(folder: &Path, start: &str, net: Net) -> Result<Self, String> {
        let (page, engine) = Page::start(folder, net).await?;
        let world = World::new();
        let lag = Duration::from_millis(std::env::var("ANSWER_MS").ok().and_then(|ms| ms.parse().ok()).unwrap_or_default());
        let state = State { front: SAFARI.into(), is_old: true, lag, ..State::default() };
        let shared = Arc::new(Shared { page: tokio::sync::Mutex::new(page), state: Mutex::new(state) });
        let eyes = Eyes { shared, others: Arc::new(world.phone(&Fate::new(&[]))), questions: AtomicUsize::new(0) };
        eyes.ask_page(json!({ "do": "go", "url": start })).await.map_err(|error| error.to_string())?;
        Ok(Self { eyes, others: world.phone(&Fate::new(&[])), secrets: Mutex::default(), engine })
    }

    /// Puts the pages of the arena into the state with which this part of a task begins. Says why, if nobody has written that down.
    #[allow(dead_code, reason = "the phone without a model has pages of its own")]
    pub async fn prepare(&self, task: &str, stage: usize) -> Result<(), String> {
        let asked = self.eyes.ask_page(json!({ "do": "prepare", "task": task, "stage": stage })).await;
        lock(&self.eyes.shared.state).is_old = true;
        asked.map(drop).map_err(|error| error.to_string())
    }

    /// From now on the phone is at least this far away, as one on mobile data is.
    #[allow(dead_code, reason = "only the phone without a model is ever far away")]
    pub fn answers_after(&self, lag: Duration) {
        let mut state = lock(&self.eyes.shared.state);
        state.lag = state.lag.max(lag);
    }

    /// The next page that is opened comes only after so long, as on the phone.
    #[allow(dead_code, reason = "the pages of the benchmark are there at once")]
    pub fn comes_after(&self, time: Duration) {
        lock(&self.eyes.shared.state).next = Some(time);
    }

    /// What is pressed next leads to another page. The one before stays for the first time, and for the second there is nothing but the name of the next one.
    #[allow(dead_code, reason = "the pages of the benchmark are there at once")]
    pub fn leads_slowly(&self, stays: Duration, is_empty: Duration) {
        lock(&self.eyes.shared.state).slow = Some((stays, is_empty));
    }

    #[allow(dead_code, reason = "the pages of the benchmark are there at once")]
    pub fn is_never_done(&self) {
        lock(&self.eyes.shared.state).is_never_done = true;
    }

    /// The page that is open has more on it than iOS tells in one answer in time.
    #[allow(dead_code, reason = "the pages of the benchmark are none of these")]
    pub fn is_too_large(&self) {
        lock(&self.eyes.shared.state).is_too_large = true;
    }

    pub fn whereabouts(&self) -> Whereabouts {
        let questions = self.eyes.questions.load(Ordering::Relaxed);
        let state = lock(&self.eyes.shared.state);
        Whereabouts { url: state.url.clone(), title: state.title.clone(), loads: state.loads, pushes: state.pushes, questions }
    }

    /// All that stands on the page of the receipt. Safari is left there.
    pub async fn receipt(&self) -> Result<String, String> {
        let answer = self.eyes.ask_page(json!({ "do": "receipt" })).await.map_err(|error| error.to_string())?;
        Ok(answer["text"].as_str().unwrap_or_default().to_owned())
    }

    /// What the last pages said on which something was pressed, and the one that is open.
    #[allow(dead_code, reason = "the phone without a model has pages of its own")]
    pub async fn trail(&self) -> Result<String, String> {
        let answer = self.eyes.ask_page(json!({ "do": "trail" })).await.map_err(|error| error.to_string())?;
        Ok(answer["text"].as_str().unwrap_or_default().to_owned())
    }

    async fn tell(&self, question: Value) -> Result<Value, PhoneError> {
        self.eyes.travel().await;
        lock(&self.eyes.shared.state).is_old = true;
        self.eyes.ask_page(question).await.map_err(broken)
    }

    fn front(&self) -> String {
        lock(&self.eyes.shared.state).front.clone()
    }
}

impl Device for BrowserPhone {
    type Eyes = Eyes;
    type Typing = ();

    fn is_in_reach(&self) -> bool {
        true
    }

    fn eyes(&self) -> &Eyes {
        &self.eyes
    }

    async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        lock(&self.eyes.shared.state).is_reader_gone = false;
        Ok(())
    }

    fn conceal(&self, elements: Vec<Element>, may_show_codes: bool) -> conceal::Concealed {
        conceal::conceal(elements, &mut lock(&self.secrets), may_show_codes)
    }

    fn is_secret(&self, field: ObjectRef) -> bool {
        lock(&self.secrets).contains(&field)
    }

    fn hide(&self, field: ObjectRef, text: &str) {
        lock(&self.secrets).hide(field, text);
    }

    async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        self.others.apps().await
    }

    async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        self.eyes.front(bundle_id);
        match bundle_id {
            SAFARI => {
                if let Some(link) = link {
                    self.tell(json!({ "do": "go", "url": link })).await?;
                    let mut state = lock(&self.eyes.shared.state);
                    state.coming = state.next.take().map(|time| Coming { until: tokio::time::Instant::now() + time, is_as_before: true });
                }
                Ok(PID)
            }
            HOME => Ok(PID),
            // the same phone behind other hands
            other => {
                self.others.open(other, link).await?;
                Ok(freefall::ax::front_app(&self.eyes).await.map_err(broken)?.pid)
            }
        }
    }

    async fn touch(&mut self, spot: Spot, hold: Duration) -> Result<(), PhoneError> {
        if self.eyes.is_elsewhere() {
            return self.others.touch(spot, hold).await;
        }
        let (x, y) = (spot.x * WIDTH, spot.y * HEIGHT);
        if spot.y < 0.03 {
            let was_small = std::mem::take(&mut lock(&self.eyes.shared.state).is_small);
            return if was_small { Ok(()) } else { self.tell(json!({ "do": "top" })).await.map(drop) };
        }
        // what is not of the page is hit where it stands, and of two on top of each other the later one
        let bar = lock(&self.eyes.shared.state).shown.iter().rev().find(|element| element.object.id < ICONS * 2 && element.frame.contains((x, y))).map(|element| element.object.id);
        match bar {
            Some(id) => self.eyes.press(id).await.map(drop).map_err(broken),
            None => self.tell(json!({ "do": "touch", "x": x, "y": y - PAGE_TOP })).await.map(drop),
        }
    }

    async fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> Result<(), PhoneError> {
        if self.eyes.is_elsewhere() {
            return self.others.drag(start, end, time).await;
        }
        // from the left edge Safari goes back
        let question = if start.x == 0.0 { json!({ "do": "back" }) } else { json!({ "do": "slide", "dy": (start.y - end.y) * HEIGHT }) };
        self.tell(question).await.map(drop)
    }

    async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        if self.eyes.is_elsewhere() {
            return self.others.slide(start, end).await;
        }
        let chosen = lock(&self.eyes.shared.state).choices.as_ref().and_then(|choices| choices.under(end.y * HEIGHT));
        match chosen {
            Some(id) => self.eyes.press(id).await.map(drop).map_err(broken),
            None => {
                lock(&self.eyes.shared.state).is_small = start.y > end.y;
                self.tell(json!({ "do": "slide", "dy": (start.y - end.y) * HEIGHT })).await.map(drop)
            }
        }
    }

    fn prepare_typing(&mut self, _text: &str) -> impl Future<Output = Result<(), PhoneError>> + use<> {
        async { Ok(()) }
    }

    async fn write_numbers(&mut self, field: ObjectRef, text: &str, ids: &[u64]) -> Result<(), PhoneError> {
        let whole = lock(&self.secrets).whole(text, ids).ok_or(PhoneError::NotTyped)?;
        self.prepare_typing(&whole).await?;
        self.paste((), field, &whole).await
    }

    async fn paste(&mut self, _typing: (), field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        if self.eyes.is_elsewhere() {
            let typing = self.others.prepare_typing(text).await?;
            return self.others.paste(typing, field, text).await;
        }
        if field.id == ADDRESS {
            let mut state = lock(&self.eyes.shared.state);
            (state.address, state.is_old) = (Some(text.to_owned()), true);
            return Ok(());
        }
        if self.tell(json!({ "do": "type", "id": field.id, "text": text })).await?["typed"] == true { Ok(()) } else { Err(PhoneError::NotTyped) }
    }

    async fn take_back(&mut self, _typing: ()) -> Result<(), PhoneError> {
        Ok(())
    }

    fn let_go(&mut self) {}

    async fn press_return(&mut self) -> Result<(), PhoneError> {
        if self.eyes.is_elsewhere() {
            return self.others.press_return().await;
        }
        self.eyes.enter().await.map_err(broken)
    }

    async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        if self.front() != SAFARI {
            return self.others.picture().await;
        }
        let answer = self.tell(json!({ "do": "picture" })).await?;
        let png = base64::engine::general_purpose::STANDARD.decode(answer["png"].as_str().unwrap_or_default()).map_err(|_| PhoneError::Missing("camera"))?;
        let page = image::load_from_memory(&png).map_err(|_| PhoneError::Missing("camera"))?.to_rgba8();
        // the whole screen, two points of the picture to one of the phone, with grey where the bars are
        let mut screen = image::RgbaImage::from_pixel(2 * WIDTH as u32, 2 * HEIGHT as u32, image::Rgba([230, 230, 232, 255]));
        image::imageops::overlay(&mut screen, &page, 0, 2 * PAGE_TOP as i64);
        let mut whole = std::io::Cursor::new(Vec::new());
        screen.write_to(&mut whole, image::ImageFormat::Png).map_err(|_| PhoneError::Missing("camera"))?;
        freefall::picture::small(whole.get_ref()).map_err(|_| PhoneError::Missing("camera"))
    }

    async fn perform(&mut self, command: &Command) -> Result<bool, PhoneError> {
        self.others.perform(command).await
    }

    async fn home_screen(&mut self) -> Result<(plist::Value, Vec<Installed>), PhoneError> {
        self.others.home_screen().await
    }

    async fn arrange(&mut self, layout: plist::Value) -> Result<(), PhoneError> {
        self.others.arrange(layout).await
    }
}
