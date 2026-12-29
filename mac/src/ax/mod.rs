//! The phone's accessibility tree: reading it, setting values in it and pressing things in it. The requests travel to an
//! iPhone in `session`; tests answer them themselves.

pub mod archive;
pub mod inspector;
pub mod session;
pub mod wire;

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use serde::{Deserialize, Serialize};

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
    #[error("the app bridge: {0}")]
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
    pub const FRONT_APP: i64 = 4;
    pub const ATTRIBUTES: i64 = 5;
    /// What is at a point: `-[AXPTranslator processHitTest:]`.
    pub const AT_POINT: i64 = 6;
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
    /// What the inspector of iOS calls the element. The screen reader knows it by itself and asks no app for it.
    pub const TOKEN: i64 = 60;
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
    pub const TEXT: u64 = 1 << 6;
    pub const DISABLED: u64 = 1 << 8;
    pub const SEARCH_FIELD: u64 = 1 << 10;
    pub const ADJUSTABLE: u64 = 1 << 12;
    pub const HEADER: u64 = 1 << 16;
    /// WebKit gives it to everything that stands on a web page (WebAccessibilityObjectWrapperIOS.mm). The number is kAXWebContentTrait of
    /// AXRuntime.
    pub const WEB: u64 = 1 << 17;
    pub const TEXT_FIELD: u64 = 1 << 18;
    pub const BACK_BUTTON: u64 = 1 << 27;
    pub const TAB: u64 = 1 << 28;
    pub const SWITCH: u64 = 1 << 53;
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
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

/// What is at a place on the screen. This is the only way to what iOS lays over an app, such as the cards of the app switcher: they
/// are in no list (seen on iOS 27.2).
pub async fn at(translator: &impl Translator, (x, y): (f64, f64)) -> Result<Option<ObjectRef>, AxError> {
    let request = Request { params: vec![("point", Param::Point(x, y)), ("displayId", Param::Int(0))], ..plain(kind::AT_POINT, None) };
    match ask(translator, request).await {
        // nothing is there, or it is just moving
        Err(AxError::Refused { .. }) => Ok(None),
        answer => Ok(answer?.result.object()),
    }
}

/// What can be seen of something that is in no list, such as Control Center: whoever is at the points of a grid, each of them once and
/// from the top to the bottom.
pub async fn scan(translator: &impl Translator, frame: Rect, columns: u32, rows: u32) -> Result<Vec<Element>, AxError> {
    let middle = |index: u32, count: u32, size: f64| (f64::from(index) + 0.5) * size / f64::from(count);
    let points = (0..rows).flat_map(|row| (0..columns).map(move |column| (frame.x + middle(column, columns, frame.width), frame.y + middle(row, rows, frame.height))));
    let hits: Vec<Result<Option<ObjectRef>, AxError>> = futures_util::stream::iter(points.map(|point| at(translator, point))).buffered(MOST_AT_ONCE / 2).collect().await;
    let mut known = HashSet::new();
    let mut objects = Vec::new();
    for hit in hits {
        objects.extend(hit?.filter(|object| known.insert((object.pid, object.id))));
    }
    let looks: Vec<Result<Element, AxError>> = futures_util::stream::iter(objects.into_iter().map(|object| look_at(translator, object))).buffered(MOST_AT_ONCE / 2).collect().await;
    looks.into_iter().filter(|look| !matches!(look, Err(AxError::Refused { .. }))).collect()
}

/// The app running as `pid`, in front or not.
pub async fn app_by_process(translator: &impl Translator, pid: i64) -> Result<ObjectRef, AxError> {
    let request = Request { params: vec![("pid", Param::Int(pid))], ..plain(kind::APP_BY_PROCESS, None) };
    ask(translator, request).await?.result.object().ok_or_else(|| AxError::Archive(format!("process {pid} shows nothing")))
}

/// Returns whether the element says it did it.
pub async fn act(translator: &impl Translator, object: ObjectRef, act: Act) -> Result<bool, AxError> {
    Ok(was_done(&ask(translator, acting(object, act)).await?))
}

/// What is asked for it.
pub fn acting(object: ObjectRef, act: Act) -> Request {
    Request { action: act as i64, ..plain(kind::ACTION, Some(object)) }
}

pub fn was_done(response: &Response) -> bool {
    response.result.int() != Some(0)
}

/// The app an element belongs to.
pub async fn bundle_id(translator: &impl Translator, object: ObjectRef) -> Result<String, AxError> {
    let request = Request { attribute: attribute::BUNDLE_ID, ..plain(kind::ATTRIBUTE, Some(object)) };
    Ok(ask(translator, request).await?.result.text())
}

/// What the inspector of iOS (`inspector`) calls an element. `None` if this iOS does not tell.
pub async fn token(translator: &impl Translator, object: ObjectRef) -> Result<Option<Vec<u8>>, AxError> {
    let request = Request { attribute: attribute::TOKEN, ..plain(kind::ATTRIBUTE, Some(object)) };
    Ok(match ask(translator, request).await?.result {
        Data::Bytes(token) => Some(token),
        // a simulator says beside it that it is one
        Data::Map(entries) => entries.into_iter().find_map(|(name, value)| match value {
            Data::Bytes(token) if name.text() == "ElementData" => Some(token),
            _ => None,
        }),
        _ => None,
    })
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

/// The elements of a page that had others in them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Skeleton(Vec<ObjectRef>);

impl Skeleton {
    pub fn of(elements: &[Element]) -> Self {
        Self(elements.iter().filter(|element| !element.children.is_empty()).map(|element| element.object).collect())
    }

    /// What is asked for together with `root`. Of another app nothing is: it may just be falling asleep, and would not answer.
    fn under(&self, root: ObjectRef) -> impl Iterator<Item = ObjectRef> {
        self.0.iter().copied().filter(move |bone| bone.pid == root.pid && bone.id != root.id)
    }
}

/// Whatever is in front, with everything that stands on it. It still holds the owner's secrets.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub elements: Vec<Element>,
    pub bundle_id: String,
}

/// Reads what is in front. `last` is the skeleton of what was read before, whatever that was.
pub async fn read_front(translator: &impl Translator, last: &Skeleton) -> Result<Page, AxError> {
    read_under(translator, front_app(translator).await?, last).await
}

/// Reads the app `root`.
pub async fn read_under(translator: &impl Translator, root: ObjectRef, last: &Skeleton) -> Result<Page, AxError> {
    let (elements, bundle_id) = tokio::join!(walk_again(translator, root, last), bundle_id(translator, root));
    Ok(Page { elements: elements?, bundle_id: bundle_id? })
}

/// `root` and everything under it in reading order. An element's children are asked for the moment its answer is in,
/// so a page costs about as many round trips as it has levels, not as many as it has elements.
pub async fn walk(translator: &impl Translator, root: ObjectRef) -> Result<Vec<Element>, AxError> {
    walk_again(translator, root, &Skeleton::default()).await
}

/// The same for a page that was read before. Mostly it is still built the same way, so all that had something in it is asked for
/// together with its root, and it takes two round trips however many levels it has. Away from home each of them takes up to a
/// quarter of a second. What is not there any more is left out, and what is new is found as in `walk`.
pub async fn walk_again(translator: &impl Translator, root: ObjectRef, last: &Skeleton) -> Result<Vec<Element>, AxError> {
    let read = |object: ObjectRef| async move { (object, look_at(translator, object).await) };
    let mut found: HashMap<(i64, u64), Element> = HashMap::new();
    let mut asked = HashSet::from([(root.pid, root.id)]);
    let mut pending = FuturesUnordered::from_iter([read(root)]);
    let mut waiting: VecDeque<ObjectRef> = last.under(root).filter(|bone| asked.insert((bone.pid, bone.id))).collect();
    loop {
        // also after an answer that brought nothing, or the rest of the page would be left out without a word
        let free = MOST_AT_ONCE - pending.len();
        pending.extend(waiting.drain(..waiting.len().min(free)).map(read));
        let Some((object, response)) = pending.next().await else { break };
        let element = match response {
            Ok(element) => element,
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

pub fn blank(object: ObjectRef) -> Element {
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;

    use super::*;

    const ANSWERS: Duration = Duration::from_millis(100);

    /// An app whose pages lie in boxes in boxes. Every answer takes its time, however many are asked for at once.
    struct Boxes {
        /// What is in each box, by its number. Whatever has nothing in it is a text.
        inside: HashMap<u64, Vec<u64>>,
    }

    impl Boxes {
        fn object(id: u64) -> ObjectRef {
            ObjectRef { pid: 7, id, is_app: id == 1 }
        }

        async fn read(&self, last: &Skeleton) -> (Vec<u64>, Skeleton, u32) {
            let start = Instant::now();
            let elements = walk_again(self, Self::object(1), last).await.expect("a page");
            let rounds = start.elapsed().as_millis() / ANSWERS.as_millis();
            (elements.iter().map(|element| element.object.id).collect(), Skeleton::of(&elements), rounds as u32)
        }
    }

    impl Translator for Boxes {
        async fn ask(&self, request: Request) -> Result<Response, AxError> {
            tokio::time::sleep(ANSWERS).await;
            let id = request.object.map(|object| object.id).unwrap_or_default();
            let is_there = id == 1 || self.inside.values().flatten().any(|other| *other == id);
            let reference = |id: &u64| Data::Object {
                class: "AXPTranslationObject".into(),
                fields: HashMap::from([("pid".into(), Data::Int(7)), ("objectID".into(), Data::Int((*id).into())), ("isApplicationElement".into(), Data::Bool(false))]),
            };
            let children = self.inside.get(&id).map(|inside| inside.iter().map(reference).collect()).unwrap_or_default();
            let result = Data::Map(vec![(Data::Int(attribute::READING_ORDER.into()), Data::List(children))]);
            Ok(Response { kind: request.kind, notification: 0, error: i64::from(!is_there), result })
        }
    }

    /// Everything that was there a moment ago is refused at once, more than is asked for together, and all of the new page has to be found after it.
    #[tokio::test(start_paused = true)]
    async fn a_page_that_took_the_place_of_a_long_one_is_read_to_its_end() {
        let last = Skeleton((1000..1100).map(Boxes::object).collect());
        let page = Boxes { inside: HashMap::from([(1, (2..200).collect())]) };
        assert_eq!(page.read(&last).await.0, (1..200).collect::<Vec<_>>());
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_is_read_again_takes_two_round_trips_however_deep_it_is() {
        let mut page = Boxes { inside: HashMap::from([(1, vec![2, 9]), (2, vec![3]), (3, vec![4, 5]), (4, vec![6]), (5, vec![7]), (7, vec![8])]) };
        let (first, skeleton, rounds) = page.read(&Skeleton::default()).await;
        assert_eq!((first, rounds), (vec![1, 2, 3, 4, 6, 5, 7, 8, 9], 6));
        let (again, skeleton, rounds) = page.read(&skeleton).await;
        assert_eq!((again, rounds), (vec![1, 2, 3, 4, 6, 5, 7, 8, 9], 2));
        // one box went away, and in another one lies a new one
        page.inside.insert(3, vec![5]);
        page.inside.remove(&4);
        page.inside.insert(7, vec![8, 10]);
        page.inside.insert(10, vec![11]);
        let (changed, _, rounds) = page.read(&skeleton).await;
        assert_eq!((changed, rounds), (vec![1, 2, 3, 5, 7, 8, 10, 11, 9], 3));
        // another app is never asked about what this one had
        let other = Skeleton(vec![ObjectRef { pid: 8, id: 3, is_app: false }]);
        assert_eq!(page.read(&other).await.2, 7);
    }
}
