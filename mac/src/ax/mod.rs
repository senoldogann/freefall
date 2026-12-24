//! The phone's accessibility tree: reading it, setting values in it and pressing things in it. The same requests work
//! on an iPhone (`session`) and on a simulator (`crate::simulator`); only the way they travel differs.

pub mod archive;
pub mod session;
pub mod wire;

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;

pub use archive::{Data, ObjectRef, Param, Request, Response};

#[derive(Debug, thiserror::Error)]
pub enum AxError {
    #[error("unreadable accessibility data: {0}")]
    Archive(String),
    #[error("the accessibility connection closed")]
    Closed,
    #[error("the phone's accessibility service is stuck")]
    Stuck,
    #[error("no answer to accessibility request {0} in time")]
    Timeout(i64),
    #[error("accessibility request {kind} failed with error {error}")]
    Refused { kind: i64, error: i64 },
    #[error("accessibility connection: {0}")]
    Io(#[from] std::io::Error),
    #[error("simulator bridge: {0}")]
    Bridge(String),
}

/// Something that answers accessibility requests. Many may be under way at once.
pub trait Translator: Send + Sync {
    fn ask(&self, request: Request) -> impl Future<Output = Result<Response, AxError>> + Send;
}

/// Request kinds of `-[AXPTranslator processTranslatorRequest:]`.
mod kind {
    pub const APP_BY_PROCESS: i64 = 1;
    pub const ATTRIBUTE: i64 = 2;
    pub const SET_ATTRIBUTE: i64 = 3;
    pub const FRONT_APP: i64 = 4;
    pub const ATTRIBUTES: i64 = 5;
    pub const ACTION: i64 = 7;
}

/// Attribute numbers, as iOS 27 answers them.
mod attribute {
    pub const BUNDLE_ID: i64 = 6;
    pub const CHILDREN: i64 = 8;
    /// Children in the order VoiceOver visits them.
    pub const READING_ORDER: i64 = 9;
    pub const FRAME: i64 = 21;
    pub const IDENTIFIER: i64 = 25;
    pub const FOCUSED: i64 = 28;
    pub const LABEL: i64 = 33;
    pub const PLACEHOLDER: i64 = 42;
    pub const VALUE: i64 = 53;
    pub const TYPE: i64 = 61;
    pub const VALUE_DESCRIPTION: i64 = 64;
    pub const TRAITS: i64 = 77;

    pub const ALL: [i64; 11] =
        [CHILDREN, READING_ORDER, FRAME, IDENTIFIER, FOCUSED, LABEL, PLACEHOLDER, VALUE, TYPE, VALUE_DESCRIPTION, TRAITS];
}

/// What can be done to an element without a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Decrement = 1,
    Cancel = 2,
    Increment = 3,
    Press = 5,
    PageDown = 6,
    ScrollToVisible = 11,
    PageUp = 12,
}

/// `UIAccessibilityTraits`, private ones included.
pub mod traits {
    pub const BUTTON: u64 = 1;
    pub const LINK: u64 = 1 << 1;
    pub const IMAGE: u64 = 1 << 2;
    pub const SELECTED: u64 = 1 << 3;
    pub const KEY: u64 = 1 << 5;
    pub const TEXT: u64 = 1 << 6;
    pub const DISABLED: u64 = 1 << 8;
    pub const SEARCH_FIELD: u64 = 1 << 10;
    pub const ADJUSTABLE: u64 = 1 << 12;
    pub const HEADER: u64 = 1 << 16;
    pub const TEXT_FIELD: u64 = 1 << 18;
    pub const BACK_BUTTON: u64 = 1 << 27;
    pub const TAB: u64 = 1 << 28;
    pub const SWITCH: u64 = 1 << 53;
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub object: ObjectRef,
    pub parent: Option<usize>,
    pub depth: usize,
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub identifier: String,
    pub frame: Rect,
    /// `XCUIElementType`
    pub kind: i64,
    pub traits: u64,
    pub is_focused: bool,
    pub children: Vec<ObjectRef>,
}

impl Element {
    pub fn has(&self, traits: u64) -> bool {
        self.traits & traits != 0
    }
}

async fn ask(translator: &impl Translator, request: Request) -> Result<Response, AxError> {
    let kind = request.kind;
    let response = translator.ask(request).await?;
    if response.error == 0 { Ok(response) } else { Err(AxError::Refused { kind, error: response.error }) }
}

/// The client type that is shown what VoiceOver would read, instead of every view an app is built from.
const READER: i64 = 0;

fn plain(kind: i64, object: Option<ObjectRef>) -> Request {
    Request { kind, attribute: 0, action: 0, object, params: Vec::new(), client: READER }
}

pub async fn front_app(translator: &impl Translator) -> Result<ObjectRef, AxError> {
    let response = ask(translator, plain(kind::FRONT_APP, None)).await?;
    response.result.object().ok_or_else(|| AxError::Archive("no app in front".into()))
}

/// The app running as `pid`, in front or not.
pub async fn app_by_process(translator: &impl Translator, pid: i64) -> Result<ObjectRef, AxError> {
    let request = Request { params: vec![("pid", Param::Int(pid))], ..plain(kind::APP_BY_PROCESS, None) };
    ask(translator, request).await?.result.object().ok_or_else(|| AxError::Archive(format!("process {pid} shows nothing")))
}

/// Replaces an element's value, for example a field's text, without a keyboard.
pub async fn set_value(translator: &impl Translator, object: ObjectRef, text: &str) -> Result<(), AxError> {
    let request = Request {
        attribute: attribute::VALUE,
        params: vec![("value", Param::Text(text.to_owned()))],
        ..plain(kind::SET_ATTRIBUTE, Some(object))
    };
    ask(translator, request).await.map(drop)
}

/// Returns whether the element says it did it.
pub async fn act(translator: &impl Translator, object: ObjectRef, act: Act) -> Result<bool, AxError> {
    let request = Request { action: act as i64, ..plain(kind::ACTION, Some(object)) };
    Ok(ask(translator, request).await?.result.int() != Some(0))
}

/// The app an element belongs to.
pub async fn bundle_id(translator: &impl Translator, object: ObjectRef) -> Result<String, AxError> {
    let request = Request { attribute: attribute::BUNDLE_ID, ..plain(kind::ATTRIBUTE, Some(object)) };
    Ok(ask(translator, request).await?.result.text())
}

/// One element as it is now.
pub async fn look_at(translator: &impl Translator, object: ObjectRef) -> Result<Element, AxError> {
    let request = Request { params: vec![("attributes", Param::Ints(attribute::ALL.to_vec()))], ..plain(kind::ATTRIBUTES, Some(object)) };
    Ok(element(object, &ask(translator, request).await?.result))
}

/// More elements than any screen has; a page that lists more is cut there.
const MOST_ELEMENTS: usize = 1500;

/// A phone that is asked about hundreds of things at once while an app is loading can choke on them.
const MOST_AT_ONCE: usize = 48;

/// `root` and everything under it in reading order. An element's children are asked for the moment its answer is in,
/// so a page costs about as many round trips as it has levels, not as many as it has elements.
pub async fn walk(translator: &impl Translator, root: ObjectRef) -> Result<Vec<Element>, AxError> {
    let read = |object: ObjectRef| async move {
        let request = Request { params: vec![("attributes", Param::Ints(attribute::ALL.to_vec()))], ..plain(kind::ATTRIBUTES, Some(object)) };
        (object, ask(translator, request).await)
    };
    let mut found: HashMap<(i64, u64), Element> = HashMap::new();
    let mut asked = HashSet::from([(root.pid, root.id)]);
    let mut pending = FuturesUnordered::from_iter([read(root)]);
    let mut waiting = VecDeque::new();
    while let Some((object, response)) = pending.next().await {
        let element = match response {
            Ok(response) => element(object, &response.result),
            // it went away while the page was read
            Err(AxError::Refused { .. }) if object != root => continue,
            Err(error) => return Err(error),
        };
        for child in &element.children {
            if asked.len() < MOST_ELEMENTS && asked.insert((child.pid, child.id)) {
                waiting.push_back(*child);
            }
        }
        found.insert((object.pid, object.id), element);
        while pending.len() < MOST_AT_ONCE
            && let Some(child) = waiting.pop_front()
        {
            pending.push(read(child));
        }
    }
    Ok(in_reading_order(root, found))
}

fn in_reading_order(root: ObjectRef, mut found: HashMap<(i64, u64), Element>) -> Vec<Element> {
    let mut ordered: Vec<Element> = Vec::with_capacity(found.len());
    let mut stack = vec![(root, None, 0)];
    while let Some((object, parent, depth)) = stack.pop() {
        let Some(element) = found.remove(&(object.pid, object.id)) else { continue };
        let index = ordered.len();
        stack.extend(element.children.iter().rev().map(|child| (*child, Some(index), depth + 1)));
        ordered.push(Element { parent, depth, ..element });
    }
    ordered
}

fn element(object: ObjectRef, answer: &Data) -> Element {
    let Data::Map(entries) = answer else { return blank(object) };
    let values: HashMap<i64, &Data> = entries.iter().filter_map(|(key, value)| Some((key.int()? as i64, value))).collect();
    let text = |name: i64| values.get(&name).map(|value| value.text()).unwrap_or_default();
    let number = |name: i64| values.get(&name).and_then(|value| value.int()).unwrap_or(0);
    let objects = |name: i64| match values.get(&name) {
        Some(Data::List(items)) => items.iter().filter_map(Data::object).collect(),
        _ => Vec::new(),
    };
    let reading_order = objects(attribute::READING_ORDER);
    let description = text(attribute::VALUE_DESCRIPTION);
    Element {
        label: text(attribute::LABEL),
        // a wheel's value is a row number, its description is what the row says
        value: if description.is_empty() { text(attribute::VALUE) } else { description },
        placeholder: text(attribute::PLACEHOLDER),
        identifier: text(attribute::IDENTIFIER),
        frame: match values.get(&attribute::FRAME) {
            Some(Data::Rect(x, y, width, height)) => Rect { x: *x, y: *y, width: *width, height: *height },
            _ => Rect::default(),
        },
        kind: number(attribute::TYPE) as i64,
        traits: number(attribute::TRAITS) as u64,
        is_focused: number(attribute::FOCUSED) == 1,
        children: if reading_order.is_empty() { objects(attribute::CHILDREN) } else { reading_order },
        ..blank(object)
    }
}

fn blank(object: ObjectRef) -> Element {
    Element {
        object,
        parent: None,
        depth: 0,
        label: String::new(),
        value: String::new(),
        placeholder: String::new(),
        identifier: String::new(),
        frame: Rect::default(),
        kind: 0,
        traits: 0,
        is_focused: false,
        children: Vec::new(),
    }
}
