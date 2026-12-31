//! The phone's accessibility tree: reading it, setting values in it and pressing things in it. The requests travel to an
//! iPhone in `session`; tests answer them themselves.

pub mod archive;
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
    pub const TYPE: i64 = 61;
    pub const VALUE_DESCRIPTION: i64 = 64;
    pub const TRAITS: i64 = 77;
    /// `AXPAttributeUserTestingSnapshot`
    pub const SNAPSHOT: i64 = 52;

    pub const ALL: [i64; 11] =
        [CHILDREN, READING_ORDER, FRAME, IDENTIFIER, FOCUSED, LABEL, PLACEHOLDER, VALUE, TYPE, VALUE_DESCRIPTION, TRAITS];
}

/// iOS's own numbers of the same, which stand in the answer about a whole page (`snapshot`). Others have asked iPhones for them (github.com/ipbtools/ipb). Numbers that nobody has
/// named are never tried: that has ended SpringBoard.
pub mod native {
    pub const LABEL: i64 = 2001;
    pub const FRAME: i64 = 2003;
    pub const TRAITS: i64 = 2004;
    pub const VALUE: i64 = 2006;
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
    /// A text field that the keys go to (`isEditing` in github.com/cashapp/AccessibilitySnapshot).
    pub const EDITING: u64 = 1 << 21;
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

/// How a whole page is built, as iOS hands it to its own tests, in one answer: what is in what, also what lies off the screen. A page of the web belongs to a process of its
/// own, whose element stands empty in its place and is asked for once more.
pub async fn snapshot(translator: &impl Translator, root: ObjectRef, attributes: &[i64]) -> Result<Data, AxError> {
    const DEEPEST: i64 = 48;
    let most = MOST_ELEMENTS as i64;
    let options = [
        ("attributes", Param::Ints(attributes.to_vec())), ("maxDepth", Param::Int(DEEPEST)), ("maxChildren", Param::Int(most)), ("maxArrayCount", Param::Int(most)),
        ("traverseFromParentsToChildren", Param::Bool(true)), ("snapshotKeyHonorModalViews", Param::Bool(false)),
    ];
    let options = Param::Map(options.map(|(name, value)| (name.to_owned(), value)).to_vec());
    let request = Request { attribute: attribute::SNAPSHOT, params: vec![("parameter", options)], ..plain(kind::ATTRIBUTE, Some(root)) };
    Ok(ask(translator, request).await?.result)
}

/// One of the things in such an answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub object: Option<ObjectRef>,
    pub parent: Option<usize>,
    pub depth: usize,
    /// Its middle, in points from the top of the screen.
    pub y: Option<f64>,
    /// How much it has to say.
    pub letters: usize,
    pub traits: u64,
}

/// All of them, each after the one it is in.
pub fn nodes(answer: &Data) -> Vec<Node> {
    let (mut nodes, mut stack) = (Vec::new(), vec![(answer, None, 0)]);
    while let Some((node, parent, depth)) = stack.pop() {
        let Data::Map(fields) = node else { continue };
        let field = |name: &str| fields.iter().find(|(key, _)| key.text() == name).map(|(_, value)| value);
        let told = |number: i64| match field("UIAccessibilitySnapshotKeyAttributes") {
            Some(Data::Map(told)) => told.iter().find(|(key, _)| key.int() == Some(number.into())).map(|(_, value)| value),
            _ => None,
        };
        let letters = |number: i64| told(number).map_or(0, |value| value.text().trim().len());
        if let Some(Data::List(children)) = field("UIAccessibilitySnapshotKeyChildren") {
            stack.extend(children.iter().rev().map(|child| (child, Some(nodes.len()), depth + 1)));
        }
        nodes.push(Node {
            object: field("UIAccessibilitySnapshotKeyElement").and_then(Data::object),
            parent,
            depth,
            y: match told(native::FRAME) {
                Some(Data::Rect(_, y, _, height)) => Some(y + height / 2.0),
                _ => None,
            },
            letters: letters(native::LABEL) + letters(native::VALUE),
            traits: told(native::TRAITS).and_then(Data::int).unwrap_or_default() as u64,
        });
    }
    nodes
}

/// What VoiceOver would stop at: whatever has a name or can be used and has nothing of that kind in it.
pub fn stops(nodes: &[Node]) -> impl Iterator<Item = &Node> {
    const USED: u64 = traits::BUTTON | traits::LINK | traits::SEARCH_FIELD | traits::ADJUSTABLE | traits::TEXT_FIELD | traits::SWITCH;
    let counts = |node: &Node| node.letters > 0 || node.traits & USED != 0;
    // those that have one of those in them. A climb ends at one that is marked already, since the climb that marked it goes on from there: so each is come by once, in whatever
    // order they are listed
    let mut holds = vec![false; nodes.len()];
    for node in nodes.iter().filter(|node| counts(node)) {
        let mut up = node.parent;
        while let Some(at) = up.filter(|at| !holds[*at]) {
            holds[at] = true;
            up = nodes[at].parent;
        }
    }
    nodes.iter().enumerate().filter(move |(at, node)| counts(node) && !holds[*at]).map(|(_, node)| node)
}

/// The pages of the web that the app `root` shows, each of which belongs to a process of its own.
pub async fn webs(translator: &impl Translator, root: ObjectRef) -> Result<Vec<ObjectRef>, AxError> {
    let app = nodes(&snapshot(translator, root, &[native::LABEL]).await?);
    Ok(app.iter().filter_map(|node| node.object).filter(|object| object.pid != root.pid).collect())
}

/// What stands on such a page from its beginning to its end, also what lies off the screen, in order and with how much each of them says. `None` if another process has a part in
/// it, of which this answer says nothing.
pub async fn stops_of(translator: &impl Translator, web: ObjectRef) -> Result<Option<Vec<(ObjectRef, usize)>>, AxError> {
    let page = nodes(&snapshot(translator, web, &[native::LABEL, native::VALUE, native::TRAITS, native::FRAME]).await?);
    let processes: HashSet<i64> = page.iter().skip(1).filter_map(|node| node.object).map(|object| object.pid).collect();
    Ok((processes.len() < 2).then(|| stops(&page).filter_map(|node| Some((node.object?, node.letters))).collect()))
}

/// These things of the app `root` in the order given, as if the screen were so long that all of them stood on it.
pub async fn read_these(translator: &impl Translator, root: ObjectRef, objects: Vec<ObjectRef>) -> Result<Page, AxError> {
    let (top, bundle_id) = tokio::try_join!(look_at(translator, root), bundle_id(translator, root))?;
    let looks: Vec<Result<Element, AxError>> = futures_util::stream::iter(objects.into_iter().map(|object| look_at(translator, object))).buffered(MOST_AT_ONCE).collect().await;
    // what went away meanwhile is not there any more
    let looks: Vec<Element> = looks.into_iter().filter(|look| !matches!(look, Err(AxError::Refused { .. }))).collect::<Result<_, _>>()?;
    let edge = |of: fn(&Rect) -> f64, pick: fn(f64, f64) -> f64| looks.iter().map(|element| of(&element.frame)).fold(of(&top.frame), pick);
    let (above, under) = (edge(|frame| frame.y, f64::min), edge(|frame| frame.y + frame.height, f64::max));
    let top = Element { frame: Rect { y: above, height: under - above, ..top.frame }, children: Vec::new(), ..top };
    let elements = std::iter::once(top).chain(looks.into_iter().map(|element| Element { parent: Some(0), depth: 1, children: Vec::new(), ..element })).collect();
    Ok(Page { elements, bundle_id })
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
    let given = number(attribute::TRAITS) as u64;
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
        traits: given,
        // a page can put the cursor into a field by itself, and then no key gets there before somebody has pressed it: what was written went nowhere, and it took 5 s until a finger
        // came (on the phone, 2026-12-31)
        is_focused: number(attribute::FOCUSED) == 1 && (given & traits::WEB == 0 || given & traits::EDITING != 0),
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

    use rand::rngs::StdRng;
    use rand::seq::SliceRandom;
    use rand::{Rng, SeedableRng};
    use tokio::time::Instant;

    use super::*;

    const ANSWERS: Duration = Duration::from_millis(100);

    #[test]
    fn a_field_of_the_web_has_the_cursor_only_if_keys_get_there() {
        let field = |given: u64| {
            let answer = Data::Map(vec![(Data::Int(attribute::FOCUSED.into()), Data::Int(1)), (Data::Int(attribute::TRAITS.into()), Data::Int(given.into()))]);
            element(ObjectRef { pid: 7, id: 1, is_app: false }, &answer).is_focused
        };
        // as a page of a converter had it that put the cursor there by itself, and after somebody had pressed the field
        assert!(!field(0x22_0006_0000) && field(0x22_0026_0000));
        assert!(field(traits::TEXT_FIELD), "an app of its own says it as it is");
    }

    /// What `stops` has to find, found the long way: everything that anything readable is in, however often it is come by.
    fn stops_the_long_way(nodes: &[Node]) -> Vec<*const Node> {
        let counts = |node: &Node| node.letters > 0 || node.traits & (traits::BUTTON | traits::LINK | traits::SEARCH_FIELD | traits::ADJUSTABLE | traits::TEXT_FIELD | traits::SWITCH) != 0;
        let holds: HashSet<usize> = nodes.iter().filter(|node| counts(node)).flat_map(|node| std::iter::successors(node.parent, |at| nodes[*at].parent)).collect();
        nodes.iter().enumerate().filter(|(at, node)| counts(node) && !holds.contains(at)).map(|(_, node)| std::ptr::from_ref(node)).collect()
    }

    fn found(nodes: &[Node]) -> Vec<*const Node> {
        stops(nodes).map(std::ptr::from_ref).collect()
    }

    /// A page of so many things, none more than `deepest` in one another, each after the one it is in. `readable` of them have a name or can be used. `down` is how likely
    /// the next one lies in the one before it, and `roots` how likely it lies in nothing.
    fn made_up(random: &mut StdRng, count: usize, deepest: usize, readable: f64, down: f64, roots: f64) -> Vec<Node> {
        let mut inside: Vec<usize> = Vec::new();
        (0..count)
            .map(|at| {
                let depth = match inside.len() {
                    0 => 0,
                    _ if random.random_bool(roots) => 0,
                    open if random.random_bool(down) => open,
                    open => random.random_range(1..=open),
                }
                .min(deepest - 1);
                inside.truncate(depth);
                let parent = inside.last().copied();
                inside.push(at);
                let mut node = Node { object: None, parent, depth, y: None, letters: 0, traits: traits::TEXT };
                if random.random_bool(readable) {
                    match random.random_range(0..7) {
                        0 => node.letters = random.random_range(1..40),
                        which => node.traits = [traits::BUTTON, traits::LINK, traits::SEARCH_FIELD, traits::ADJUSTABLE, traits::TEXT_FIELD, traits::SWITCH][which - 1],
                    }
                }
                node
            })
            .collect()
    }

    /// The same page with its things in any order.
    fn shuffled(random: &mut StdRng, nodes: &[Node]) -> Vec<Node> {
        let mut order: Vec<usize> = (0..nodes.len()).collect();
        order.shuffle(random);
        let mut place = vec![0; nodes.len()];
        for (new, old) in order.iter().enumerate() {
            place[*old] = new;
        }
        order.iter().map(|old| Node { parent: nodes[*old].parent.map(|parent| place[parent]), ..nodes[*old].clone() }).collect()
    }

    #[test]
    fn it_stops_at_the_same_things_in_the_same_order_as_the_long_way() {
        let mut random = StdRng::seed_from_u64(27);
        let (mut deepest_seen, mut largest_seen) = (0, 0);
        for round in 0..1024 {
            let count = match round % 4 {
                0 => random.random_range(0..8),
                1 => random.random_range(8..200),
                _ => random.random_range(200..=MOST_ELEMENTS),
            };
            // nothing readable, all of it, hardly any, and some
            let readable = [0.0, 1.0, 0.02, 0.4][round / 4 % 4];
            // a mixed page, one as deep as iOS is asked to go, one long chain, and a flat one; with one root or several
            let (deepest, down) = [(random.random_range(1..=48), 0.7), (48, 0.95), (MOST_ELEMENTS, 1.0), (2, 0.5)][round / 16 % 4];
            let roots = if deepest < MOST_ELEMENTS { [0.0, 0.05][round / 64 % 2] } else { 0.0 };
            let page = made_up(&mut random, count, deepest, readable, down, roots);
            assert!(page.iter().enumerate().all(|(at, node)| node.parent.is_none_or(|parent| parent < at)));
            assert_eq!(found(&page), stops_the_long_way(&page), "round {round}");
            let mixed = shuffled(&mut random, &page);
            assert_eq!(found(&mixed), stops_the_long_way(&mixed), "round {round}, out of order");
            deepest_seen = deepest_seen.max(page.iter().map(|node| node.depth + 1).max().unwrap_or_default());
            largest_seen = largest_seen.max(page.len());
        }
        assert!(deepest_seen > 1400 && largest_seen > 1400, "{deepest_seen} deep, {largest_seen} large");
    }

    #[test]
    fn it_stops_at_what_is_innermost_of_what_can_be_read_or_used() {
        let node = |parent: Option<usize>, letters: usize, traits: u64| Node { object: None, parent, depth: 0, y: None, letters, traits };
        // a named box with a silent box in it, with a button and a picture; a named thing beside them, and one that is in nothing
        let page = [node(None, 3, 0), node(Some(0), 0, 0), node(Some(1), 0, traits::BUTTON), node(Some(1), 0, traits::IMAGE), node(Some(0), 4, 0), node(None, 1, 0)];
        assert_eq!(found(&page), [2, 4, 5].map(|at| std::ptr::from_ref(&page[at])));
    }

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
