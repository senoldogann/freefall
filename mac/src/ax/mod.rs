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
    /// What is in front is nothing for this one (`here::turns`).
    #[error("another request has the screen")]
    Taken,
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
    /// One of several, of which only one can be chosen on a page of the web (`_axRadioButtonTrait` of WebAccessibilityObjectWrapperIOS.mm; the number was seen in a simulator).
    pub const RADIO: u64 = 1 << 20;
    /// WebKit gives it to everything that stands on a web page (WebAccessibilityObjectWrapperIOS.mm). The number is kAXWebContentTrait of
    /// AXRuntime.
    pub const WEB: u64 = 1 << 17;
    pub const TEXT_FIELD: u64 = 1 << 18;
    /// A text field that the keys go to (`isEditing` in github.com/cashapp/AccessibilitySnapshot).
    pub const EDITING: u64 = 1 << 21;
    pub const BACK_BUTTON: u64 = 1 << 27;
    pub const TAB: u64 = 1 << 28;
    /// Where a link leads somebody has been already. This one and the next two are kAXVisitedTrait, kAXScrollableTrait and kAXTextOperationsAvailableTrait of AXRuntime.
    pub const VISITED: u64 = 1 << 32;
    /// iOS gives these two to everything on a page of the web (1,662 things of six pages, 2026-12-31).
    pub const SCROLLABLE: u64 = 1 << 33;
    pub const TEXT_OPERATIONS: u64 = 1 << 37;
    /// A list of choices that is closed (kAXPopupButtonTrait).
    pub const POPUP: u64 = 1 << 40;
    /// A text in a view of its own, with bars to move it (`textArea` in github.com/cashapp/AccessibilitySnapshot).
    pub const TEXT_AREA: u64 = 1 << 47;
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
    pub label: String,
    pub value: String,
    /// In points of the screen, also where it lies off it.
    pub frame: Option<Rect>,
    pub traits: u64,
}

impl Node {
    /// How much it has to say.
    fn letters(&self) -> usize {
        self.label.trim().len() + self.value.trim().len()
    }

    /// The thing itself, where nothing more can be known of it: a text, a link, a heading, a button or a picture that is nothing else besides. Whatever has any other trait may have a
    /// hint, a choice or a secret, of which this answer does not say anything.
    pub fn told(&self) -> Option<Element> {
        const PLAIN: u64 = traits::TEXT | traits::LINK | traits::HEADER | traits::BUTTON | traits::IMAGE | traits::WEB | traits::SELECTED | traits::DISABLED | traits::VISITED | traits::SCROLLABLE | traits::TEXT_OPERATIONS;
        let (object, frame) = self.object.zip(self.frame)?;
        let kind = if self.traits & traits::BUTTON == 0 { 0 } else { BUTTON };
        (self.traits & !PLAIN == 0).then(|| Element { label: self.label.clone(), value: self.value.clone(), frame, traits: self.traits, kind, ..blank(object) })
    }
}

/// The `XCUIElementType` number of a button.
const BUTTON: i64 = 9;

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
        let text = |number: i64| told(number).map(Data::text).unwrap_or_default();
        if let Some(Data::List(children)) = field("UIAccessibilitySnapshotKeyChildren") {
            stack.extend(children.iter().rev().map(|child| (child, Some(nodes.len()), depth + 1)));
        }
        nodes.push(Node {
            object: field("UIAccessibilitySnapshotKeyElement").and_then(Data::object),
            parent,
            depth,
            label: text(native::LABEL),
            value: text(native::VALUE),
            frame: match told(native::FRAME) {
                Some(Data::Rect(x, y, width, height)) => Some(Rect { x: *x, y: *y, width: *width, height: *height }),
                _ => None,
            },
            traits: told(native::TRAITS).and_then(Data::int).unwrap_or_default() as u64,
        });
    }
    nodes
}

/// What VoiceOver would stop at: whatever has a name or can be used and has nothing of that kind in it. A field is one thing with what is written in it, and so is whatever has a name of its own
/// and shows its value inside, as a field for a day does. Without that the search of a page was two texts, and a letter that somebody had begun a text and no field (on the phone and in Safari
/// in a simulator, 2026-12-31).
pub fn stops(nodes: &[Node]) -> impl Iterator<Item = &Node> {
    const FIELD: u64 = traits::SEARCH_FIELD | traits::ADJUSTABLE | traits::TEXT_FIELD | traits::POPUP;
    const USED: u64 = traits::BUTTON | traits::LINK | traits::SWITCH | FIELD;
    let counts = |node: &Node| node.letters() > 0 || node.traits & USED != 0;
    let above = |node: &Node| std::iter::successors(node.parent, |at| nodes[*at].parent);
    let inside = |at: usize| nodes[at + 1..].iter().take_while(move |node| node.depth > nodes[at].depth).filter(|node| counts(node));
    let shows_its_value = |at: usize| {
        let Node { label, value, .. } = &nodes[at];
        let mut inside = inside(at).peekable();
        !label.trim().is_empty() && !value.trim().is_empty() && label != value && inside.peek().is_some() && inside.all(|node| node.label == *value || node.value == *value)
    };
    // on a page of the web the name of a button knows that it stands on one, and in an app it is a text
    let is_named_inside = |at: usize| nodes[at].traits & traits::BUTTON != 0 && inside(at).all(|node| node.traits & traits::BUTTON == 0 && node.label == nodes[at].label);
    let whole: HashSet<usize> = (0..nodes.len()).filter(|at| nodes[*at].traits & (FIELD | traits::TEXT_AREA) != 0 || shows_its_value(*at) || is_named_inside(*at)).collect();
    let is_part = |node: &Node| above(node).any(|at| whole.contains(&at));
    let holds: HashSet<usize> = nodes.iter().filter(|node| counts(node)).flat_map(above).collect();
    let kept: Vec<bool> = nodes.iter().enumerate().map(|(at, node)| counts(node) && !is_part(node) && (whole.contains(&at) || !holds.contains(&at))).collect();
    nodes.iter().zip(kept).filter(|(_, is_kept)| *is_kept).map(|(node, _)| node)
}

/// The pages of the web that the app `root` shows, each of which belongs to a process of its own.
pub async fn webs(translator: &impl Translator, root: ObjectRef) -> Result<Vec<ObjectRef>, AxError> {
    let app = nodes(&snapshot(translator, root, &[native::LABEL]).await?);
    Ok(app.iter().filter_map(|node| node.object).filter(|object| object.pid != root.pid).collect())
}

/// One of the things that stand on a page.
#[derive(Debug, Clone)]
pub struct Stop {
    pub object: ObjectRef,
    /// How much it has to say.
    pub letters: usize,
    /// What is known of it already.
    pub told: Option<Element>,
    /// In points of the screen, also where it lies off it.
    pub frame: Option<Rect>,
}

/// What a page keeps back, as far as that shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Untold {
    #[default]
    Nothing,
    /// More than a screen of it has nothing on it: a large picture, or a text that is not told.
    Stretch,
    /// Its texts. It leaves them to be drawn once somebody comes near (`content-visibility: auto`), and WebKit goes past what is not drawn when it collects the words (`TextIterator`). A
    /// button or a heading has its name once it is drawn, and a text is never told, not even where it is on the screen (iPhone simulator with iOS 27.2, 2026-12-31).
    Texts,
}

/// What stands on such a page from its beginning to its end, also what lies off the screen, in order.
#[derive(Debug, Clone)]
pub struct Told {
    pub stops: Vec<Stop>,
    pub untold: Untold,
    /// All of it. One that is shorter than the screen is as high as that (simulator with iOS 27.2, 2026-12-31).
    pub height: f64,
}

/// What stands before a line of a list on a page of the web, "•" or "2", is a thing of its own there. 136 of the 352 things on one page were told as buttons that do nothing, and in an exam one
/// stood before every answer (on the phone and in Safari in a simulator, 2026-12-31).
pub fn is_mark(label: &str, value: &str, traits: u64) -> bool {
    const PLAIN: u64 = traits::WEB | traits::SCROLLABLE | traits::TEXT_OPERATIONS | traits::VISITED;
    let mark = label.trim().trim_end_matches(['.', ')']);
    let is_made_of = |letters: fn(char) -> bool| mark.chars().all(letters);
    let is_number = (1..=4).contains(&mark.len()) && (is_made_of(|letter| letter.is_ascii_digit()) || is_made_of(|letter| "ivxIVX".contains(letter)) || mark.len() == 1 && is_made_of(|letter| letter.is_ascii_alphabetic()));
    let is_dot = mark.chars().count() == 1 && !mark.contains(char::is_alphanumeric);
    traits & traits::WEB != 0 && traits & !PLAIN == 0 && value.is_empty() && (is_number || is_dot)
}

/// Without what lies to the right of a screen of this width for good, such as a menu that is pushed in from there. A row or a table that goes on there stays whole: of what was put on the page just
/// before it something stands on the same line. Of twelve things in a row two were told, and no word of the others. What lies to the left is told as if it stood at the left edge (Safari in a
/// simulator, iOS 27.2, 2026-12-31).
pub fn within_reach(stops: Vec<Stop>, width: f64) -> Vec<Stop> {
    /// So many things before it are looked at: a row may have several in each of its boxes.
    const NEAR: usize = 12;
    let shares_a_line = |one: Rect, other: Rect| (one.y - other.y).abs() < 2.0 || (one.center().1 - other.center().1).abs() < 2.0;
    stops.into_iter().fold(Vec::new(), |mut reached: Vec<Stop>, stop| {
        let near = reached.iter().rev().take(NEAR).filter_map(|other| other.frame);
        if stop.frame.is_none_or(|frame| frame.center().0 <= width || near.into_iter().any(|other| shares_a_line(frame, other))) {
            reached.push(stop);
        }
        reached
    })
}

/// `None` if another process has a part in it, of which this answer says nothing.
pub async fn told_by(translator: &impl Translator, web: ObjectRef) -> Result<Option<Told>, AxError> {
    let page = nodes(&snapshot(translator, web, &[native::LABEL, native::VALUE, native::TRAITS, native::FRAME]).await?);
    let processes: HashSet<i64> = page.iter().skip(1).filter_map(|node| node.object).map(|object| object.pid).collect();
    let height = page.iter().filter_map(|node| node.frame).map(|frame| frame.height).fold(0.0, f64::max);
    Ok((processes.len() < 2).then(|| Told { stops: to_stop_at(&page), untold: untold(&page), height }))
}

fn to_stop_at(nodes: &[Node]) -> Vec<Stop> {
    stops(nodes).filter_map(|node| Some(Stop { object: node.object?, letters: node.letters(), told: node.told(), frame: node.frame })).collect()
}

/// Of an exam of fifty questions 188 of 212 buttons had no name, and it was told as read to its end (on the phone, 2026-12-31). How long a page is it says itself: "The size of the web area
/// should be the content size, not the clipped size." (WebKit, `AccessibilityRenderObject::boundingBoxRect`)
fn untold(page: &[Node]) -> Untold {
    const SCREEN: f64 = 1000.0;
    /// So many of them without a name are no oversight.
    const NAMELESS: usize = 6;
    let is_far = |frame: Rect| frame.y > 1.5 * SCREEN || frame.y + frame.height < -0.5 * SCREEN;
    let is_heading = |node: &Node| node.traits & traits::HEADER != 0;
    let has_name = |node: &Node| !node.label.trim().is_empty() || !node.value.trim().is_empty() && !is_heading(node);
    // buttons, links and headings are there before they are drawn, and texts are not; the mark before a line of a list says nothing of the line
    let far = stops(page).filter(|node| node.frame.is_some_and(is_far) && !is_mark(&node.label, &node.value, node.traits));
    let (named, texts): (Vec<&Node>, Vec<&Node>) = far.partition(|node| node.traits & (traits::BUTTON | traits::LINK) != 0 || is_heading(node));
    let nameless = named.iter().filter(|node| !has_name(node)).count();
    if nameless >= NAMELESS && nameless * 2 > named.len() && texts.len() * 2 < nameless {
        return Untold::Texts;
    }
    let mut places: Vec<(f64, f64)> = stops(page).filter_map(|node| node.frame).map(|frame| (frame.y, frame.y + frame.height)).collect();
    places.sort_by(|one, other| one.0.total_cmp(&other.0));
    let end = page.iter().filter_map(|node| node.frame).map(|frame| frame.y + frame.height).fold(f64::NEG_INFINITY, f64::max);
    let mut reached = places.first().map_or(end, |(top, _)| *top);
    let is_empty_somewhere = places.into_iter().chain([(end, end)]).any(|(top, bottom)| {
        let is_empty = top - reached > SCREEN;
        reached = reached.max(bottom);
        is_empty
    });
    if is_empty_somewhere { Untold::Stretch } else { Untold::Nothing }
}

/// So many of the things that are known already are asked all the same, spread over the page.
const CHECKED: usize = 8;

/// Whether a thing that is asked says what the page has said of it. Its place is left out, for a page may have moved meanwhile.
fn is_as_told(told: &Element, asked: &Element) -> bool {
    /// `XCUIElementType` numbers that make something else of a thing than its traits do: a button, a field, a switch, a tab and the like.
    const SAYS_MORE: [i64; 12] = [BUTTON, 33, 39, 40, 41, 44, 45, 49, 50, 52, 79, 80];
    let is_near = |one: f64, other: f64| (one - other).abs() < 1.0;
    let is_as_large = is_near(told.frame.width, asked.frame.width) && is_near(told.frame.height, asked.frame.height);
    (&told.label, &told.value, told.traits) == (&asked.label, &asked.value, asked.traits) && is_as_large && asked.placeholder.is_empty() && (asked.kind == told.kind || !SAYS_MORE.contains(&asked.kind))
}

/// What each of these says. Where it is not asked, that is what is known of it.
async fn looks(translator: &impl Translator, stops: &[Stop], is_asked: impl Fn(usize) -> bool) -> Vec<Result<Element, AxError>> {
    let look = |(at, stop): (usize, &Stop)| {
        let (object, told) = (stop.object, stop.told.clone().filter(|_| !is_asked(at)));
        async move {
            match told {
                Some(element) => Ok(element),
                None => look_at(translator, object).await,
            }
        }
    };
    futures_util::stream::iter(stops.iter().enumerate().map(look)).buffered(MOST_AT_ONCE).collect().await
}

/// These things of the app `root` in the order given, as if the screen were so long and so wide that all of them stood on it. Only what is not known yet is asked for: to have each text of a page
/// told once more took 1.5 of the 2.4 s of 600 things (on the phone, 2026-12-31). If one of those that are asked all the same says something else, all of them are asked: another version
/// of iOS may tell a whole page in another way.
pub async fn read_these(translator: &impl Translator, root: ObjectRef, stops: Vec<Stop>) -> Result<Page, AxError> {
    let known: Vec<usize> = stops.iter().enumerate().filter(|(_, stop)| stop.told.is_some()).map(|(at, _)| at).collect();
    let checked: HashSet<usize> = known.iter().step_by(known.len().div_ceil(CHECKED).max(1)).copied().collect();
    let (top, bundle_id, first) = tokio::join!(look_at(translator, root), bundle_id(translator, root), looks(translator, &stops, |at| checked.contains(&at)));
    let (top, bundle_id) = (top?, bundle_id?);
    let others = stops.iter().zip(&first).filter(|(stop, look)| matches!((&stop.told, look), (Some(told), Ok(asked)) if !is_as_told(told, asked))).count();
    let looks = if others == 0 { first } else {
        tracing::warn!(others, checked = checked.len(), "a page said something else than the things on it, so each of them is asked");
        looks(translator, &stops, |_| true).await
    };
    // what went away meanwhile is not there any more
    let looks: Vec<Element> = looks.into_iter().filter(|look| !matches!(look, Err(AxError::Refused { .. }))).collect::<Result<_, _>>()?;
    let edge = |of: fn(&Rect) -> f64, pick: fn(f64, f64) -> f64| looks.iter().map(|element| of(&element.frame)).fold(of(&top.frame), pick);
    let (above, under) = (edge(|frame| frame.y, f64::min), edge(|frame| frame.y + frame.height, f64::max));
    let (left, right) = (edge(|frame| frame.x, f64::min), edge(|frame| frame.x + frame.width, f64::max));
    let top = Element { frame: Rect { x: left, y: above, width: right - left, height: under - above }, children: Vec::new(), ..top };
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

/// The same, or None if it stands nowhere any more. To a press on what a page of the web has written anew since iOS says yes, and nothing happens; asked what it is, it tells neither a name nor a
/// trait nor a place (simulator with iOS 27.2, 2026-12-31).
pub async fn standing(translator: &impl Translator, object: ObjectRef) -> Result<Option<Element>, AxError> {
    match look_at(translator, object).await {
        Ok(element) => Ok(Some(element).filter(|element| element.traits != 0 || !element.label.is_empty() || element.frame != Rect::default())),
        Err(AxError::Refused { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

pub async fn is_there(translator: &impl Translator, object: ObjectRef) -> Result<bool, AxError> {
    Ok(standing(translator, object).await?.is_some())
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
    let (elements, bundle_id) = (elements?, bundle_id?);
    // what the answer about a view does to other apps nobody has tried
    let elements = if bundle_id == SAFARI { with_its_question(translator, elements).await? } else { elements };
    Ok(Page { elements, bundle_id })
}

const SAFARI: &str = "com.apple.mobilesafari";

/// With what a page of the web asks (`confirm` in JavaScript). It stands in a view over the whole app, of which the order of VoiceOver tells nothing, and whoever read the screen found it empty
/// (Safari in a simulator, iOS 27.2, 2026-12-31).
async fn with_its_question(translator: &impl Translator, mut elements: Vec<Element>) -> Result<Vec<Element>, AxError> {
    let Some((app, screen)) = elements.first().map(|app| (app.object, app.frame)) else { return Ok(elements) };
    let covers_all = |frame: Rect| frame.width >= screen.width && frame.height >= screen.height;
    let says_nothing = |element: &Element| element.kind == 0 && element.children.is_empty() && [&element.label, &element.value, &element.identifier].into_iter().all(String::is_empty);
    // a page of the web belongs to a process of its own and is none of them
    let Some(at) = elements.iter().skip(1).position(|element| element.object.pid == app.pid && covers_all(element.frame) && says_nothing(element)).map(|at| at + 1) else { return Ok(elements) };
    let answer = match snapshot(translator, elements[at].object, &[native::LABEL, native::VALUE, native::TRAITS, native::FRAME]).await {
        // he has answered it meanwhile
        Err(AxError::Refused { .. }) => return Ok(elements),
        answer => answer?,
    };
    let looks = looks(translator, &to_stop_at(&nodes(&answer)), |_| false).await;
    let inside = looks.into_iter().filter(|look| !matches!(look, Err(AxError::Refused { .. }))).collect::<Result<Vec<_>, _>>()?;
    for element in &mut elements[at + 1..] {
        element.parent = element.parent.map(|parent| if parent > at { parent + inside.len() } else { parent });
    }
    let depth = elements[at].depth + 1;
    elements[at].children = inside.iter().map(|element| element.object).collect();
    elements.splice(at + 1..at + 1, inside.into_iter().map(|element| Element { parent: Some(at), depth, children: Vec::new(), ..element }));
    Ok(elements)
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

    /// A page whose things are called by their number, and how often anything was asked.
    struct Lines {
        name: &'static str,
        asked: std::sync::atomic::AtomicUsize,
    }

    impl Translator for Lines {
        async fn ask(&self, request: Request) -> Result<Response, AxError> {
            self.asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let id = request.object.map(|object| object.id).unwrap_or_default();
            let fields = [(attribute::LABEL, Data::Text(format!("{} {id}", self.name))), (attribute::TRAITS, Data::Int((traits::TEXT | traits::WEB).into())), (attribute::FRAME, Data::Rect(0.0, 0.0, 100.0, 20.0))];
            Ok(Response { kind: request.kind, notification: 0, error: 0, result: Data::Map(fields.into_iter().map(|(name, value)| (Data::Int(name.into()), value)).collect()) })
        }
    }

    /// How deep a thing lies in a view, its number, traits, name, value and place.
    type Inside = (usize, u64, u64, &'static str, &'static str, [f64; 4]);

    /// A page of the web that asks something (`confirm` in JavaScript), as Safari has told it in a simulator (iOS 27.2, 2026-12-31): the order ends in a view over all of it that says nothing.
    struct Asking(&'static str);

    impl Asking {
        const SCREEN: Data = Data::Rect(0.0, 0.0, 402.0, 874.0);

        const INSIDE: [Inside; 9] = [
            (0, 2, 0x2_0000_0000, "", "", [0.0, 0.0, 402.0, 874.0]),
            (1, 4, 0x2_0000_0000, "", "", [20.0, 371.0, 362.0, 97.0]),
            (2, 5, 0x8022_0000_0040, "", "Remove it from the list?", [20.0, 371.0, 362.0, 54.0]),
            (3, 6, 0x8002_0000_0040, "", "Remove it from the list?", [40.0, 387.0, 178.0, 22.0]),
            (3, 7, 0x2_0000_1000, "Vertical scroll bar, 1 page", "0%", [349.0, 371.0, 30.0, 54.0]),
            (2, 8, 0x2_0000_0001, "Cancel", "", [228.0, 425.0, 56.0, 33.0]),
            (3, 9, 0x2_0000_0040, "Cancel", "", [228.0, 431.0, 56.0, 21.0]),
            (2, 10, 0x2_0000_0001, "OK", "", [304.0, 425.0, 58.0, 33.0]),
            (3, 11, 0x2_0000_0040, "OK", "", [304.0, 431.0, 58.0, 21.0]),
        ];

        fn reference(id: u64) -> Data {
            Data::Object {
                class: "AXPTranslationObject".into(),
                fields: HashMap::from([("pid".into(), Data::Int(7)), ("objectID".into(), Data::Int(id.into())), ("isApplicationElement".into(), Data::Bool(id == 1))]),
            }
        }

        fn tree(at: usize) -> Data {
            let (depth, id, traits, label, value, [x, y, width, height]) = Self::INSIDE[at];
            let children = (at + 1..Self::INSIDE.len()).take_while(|next| Self::INSIDE[*next].0 > depth).filter(|next| Self::INSIDE[*next].0 == depth + 1).map(Self::tree).collect();
            let told = [(native::LABEL, Data::Text(label.into())), (native::VALUE, Data::Text(value.into())), (native::TRAITS, Data::Int(traits.into())), (native::FRAME, Data::Rect(x, y, width, height))];
            let field = |name: &str, value: Data| (Data::Text(format!("UIAccessibilitySnapshotKey{name}")), value);
            let told = Data::Map(told.into_iter().map(|(name, value)| (Data::Int(name.into()), value)).collect());
            Data::Map(vec![field("Element", Self::reference(id)), field("Attributes", told), field("Children", Data::List(children))])
        }
    }

    impl Translator for Asking {
        async fn ask(&self, request: Request) -> Result<Response, AxError> {
            let id = request.object.map(|object| object.id).unwrap_or_default();
            let fields = match id {
                1 => vec![(attribute::LABEL, Data::Text("Safari".into())), (attribute::FRAME, Self::SCREEN), (attribute::READING_ORDER, Data::List(vec![Self::reference(2), Self::reference(3)]))],
                2 => vec![(attribute::TRAITS, Data::Int(0x2_0000_0000)), (attribute::FRAME, Self::SCREEN)],
                3 => vec![(attribute::LABEL, Data::Text("Back".into())), (attribute::TRAITS, Data::Int(0x2_0000_0001))],
                _ => {
                    let (_, _, traits, label, value, _) = Self::INSIDE.into_iter().find(|(_, other, ..)| *other == id).expect("a thing of the question");
                    vec![(attribute::LABEL, Data::Text(label.into())), (attribute::VALUE, Data::Text(value.into())), (attribute::TRAITS, Data::Int(traits.into()))]
                }
            };
            let result = match request.attribute {
                attribute::SNAPSHOT => Self::tree(0),
                attribute::BUNDLE_ID => Data::Text(self.0.into()),
                _ => Data::Map(fields.into_iter().map(|(name, value)| (Data::Int(name.into()), value)).collect()),
            };
            Ok(Response { kind: request.kind, notification: 0, error: 0, result })
        }
    }

    #[tokio::test]
    async fn what_a_page_of_the_web_asks_is_read() {
        let read = async |app: &'static str| read_under(&Asking(app), ObjectRef { pid: 7, id: 1, is_app: true }, &Skeleton::default()).await.expect("a page").elements;
        let told = |page: &[Element]| page.iter().map(|element| (element.object.id, element.label.clone(), element.value.clone(), element.parent)).collect::<Vec<_>>();
        let line = |id: u64, label: &str, value: &str, parent: Option<usize>| (id, label.to_owned(), value.to_owned(), parent);
        assert_eq!(told(&read(SAFARI).await), [line(1, "Safari", "", None), line(2, "", "", Some(0)), line(5, "", "Remove it from the list?", Some(1)), line(8, "Cancel", "", Some(1)), line(10, "OK", "", Some(1)), line(3, "Back", "", Some(0))]);
        assert_eq!(told(&read("com.apple.mobilenotes").await).len(), 3);
    }

    /// The traits as the phone gives them. No page of a test had the two that everything has there, so on the phone nothing was known and each thing was asked (2026-12-31).
    #[test]
    fn of_a_text_a_link_and_a_button_nothing_more_can_be_known() {
        let is_told = |traits: u64| Node { object: Some(ObjectRef { pid: 7, id: 2, is_app: false }), parent: None, depth: 1, label: "Kosullar".into(), value: String::new(), frame: Some(Rect::default()), traits }.told().is_some();
        let plain = [("text", 0x22_0002_0040), ("link", 0x22_0002_0042), ("link to where he has been", 0x23_0002_0042), ("heading", 0x22_0003_0040), ("picture that leads somewhere", 0x22_0002_0006), ("button", 0x22_0002_0001), ("something without a trait of its own", 0x22_0002_0000)];
        for (name, traits) in plain {
            assert!(is_told(traits), "{name}");
        }
        for (name, traits) in [("list of choices", 0x122_0002_0000), ("field", 0x22_0006_0000), ("switch", 0x20_0022_0002_0001), ("tab", 0x22_1002_0008)] {
            assert!(!is_told(traits), "{name}");
        }
    }

    /// The boxes of three fields as Safari has told them in a simulator (iOS 27.2, 2026-12-31).
    #[test]
    fn a_field_is_one_thing_with_what_is_written_in_it() {
        const TEXT: u64 = 0x22_0002_0040;
        const FIELD: u64 = 0x22_0006_0000;
        let tree = [
            (0, 0, "Zoo", ""), (1, 0x22_0003_0000, "Fields", "2"), (2, TEXT | traits::HEADER, "Fields", ""), (1, FIELD, "Letter", "Dear all"), (2, 0, "Dear all", ""), (3, TEXT, "Dear all", ""), (2, TEXT, "Dear all", ""),
            (1, 0, "Day", "8.3.2027"), (2, 0, "8.3.2027", ""), (3, TEXT, "8.3.2027", ""), (1, 0, "", ""), (2, TEXT, "Before", ""), (2, 0x22_0002_0042, "Terms", ""), (1, traits::POPUP, "Size", "Large"),
        ];
        let nodes = tree.iter().enumerate().map(|(at, (depth, traits, label, value))| {
            let parent = tree[..at].iter().rposition(|(above, ..)| above < depth);
            Node { object: None, parent, depth: *depth, label: (*label).into(), value: (*value).into(), frame: None, traits: *traits }
        }).collect::<Vec<_>>();
        let told: Vec<&str> = stops(&nodes).map(|node| node.label.as_str()).collect();
        assert_eq!(told, ["Fields", "Letter", "Day", "Before", "Terms", "Size"]);
        assert_eq!(stops(&nodes).filter(|node| node.label == "Letter").map(|node| (node.traits, node.value.as_str())).collect::<Vec<_>>(), [(FIELD, "Dear all")]);
    }

    #[test]
    fn a_row_is_within_reach_and_a_menu_beside_the_screen_is_not() {
        let stop = |id: usize, x: f64, y: f64| Stop { object: ObjectRef { pid: 7, id: id as u64, is_app: false }, letters: 5, told: None, frame: Some(Rect { x, y, width: 100.0, height: 40.0 }) };
        let reached = |places: &[(f64, f64)]| within_reach(places.iter().enumerate().map(|(id, (x, y))| stop(id, *x, *y)).collect(), 402.0).iter().map(|stop| stop.object.id).collect::<Vec<_>>();
        // a menu that nobody has opened, a heading, and a row of which three are in sight
        let menu = (0..5).map(|line| (420.0, 30.0 + 44.0 * f64::from(line)));
        let row = (0..8).map(|at| (16.0 + 110.0 * f64::from(at), 300.0));
        assert_eq!(reached(&menu.chain([(16.0, 252.0)]).chain(row).collect::<Vec<_>>()), (5..14).collect::<Vec<_>>());
    }

    #[test]
    fn a_page_that_keeps_its_texts_back_is_known_by_what_has_no_name() {
        let node = |traits: u64, label: &str, value: &str, y: usize| Node { object: Some(ObjectRef { pid: 7, id: y as u64 + 2, is_app: false }), parent: Some(0), depth: 1, label: label.into(), value: value.into(), frame: Some(Rect { x: 8.0, y: y as f64, width: 380.0, height: 40.0 }), traits };
        let page = |things: Vec<Node>| {
            let end = things.iter().filter_map(|node| node.frame).map(|frame| frame.y + frame.height).fold(0.0, f64::max);
            let whole = Node { object: None, parent: None, depth: 0, label: "Page".into(), value: String::new(), frame: Some(Rect { x: 0.0, y: 0.0, width: 402.0, height: end }), traits: 0 };
            std::iter::once(whole).chain(things).collect::<Vec<_>>()
        };
        const BUTTON: u64 = 0x22_0002_0001;
        const TEXT: u64 = 0x22_0002_0040;
        const HEADING: u64 = 0x22_0003_0000;
        let every = |step: usize, thing: &dyn Fn(usize) -> Vec<Node>| page((0..60).flat_map(|at| thing(at * step)).collect());
        // as Safari has told an exam and a text in a simulator (iOS 27.2, 2026-12-31): near the screen a button and a heading have their names, and a text is nowhere
        let drawn = |y: usize, name: &'static str| if y < 1200 { name } else { "" };
        assert_eq!(untold(&every(200, &|y| vec![node(BUTTON, drawn(y, "A yes"), "", y), node(BUTTON, drawn(y, "B no"), "", y + 50)])), Untold::Texts);
        assert_eq!(untold(&every(400, &|y| vec![node(HEADING, drawn(y, "Part"), "2", y)])), Untold::Texts);
        // the marks of its lists are told all the same, and a link has no more of a name than a button
        const LINK: u64 = 0x22_0002_0042;
        const MARK: u64 = 0x22_0002_0000;
        assert_eq!(untold(&every(200, &|y| vec![node(MARK, "1", "", y), node(BUTTON, drawn(y, "A yes"), "", y), node(MARK, "•", "", y + 50), node(LINK, drawn(y, "More"), "", y + 50)])), Untold::Texts);
        // a talk among many, with a heart and an arrow under each line that nobody has named
        assert_eq!(untold(&every(200, &|y| vec![node(TEXT, "Somebody says something", "", y), node(BUTTON, "", "", y + 50), node(BUTTON, "", "", y + 100)])), Untold::Nothing);
        assert_eq!(untold(&every(1200, &|y| vec![node(TEXT, "A line between two large pictures", "", y)])), Untold::Stretch);
    }

    /// An update of iOS may tell a page in another way than the things on it, and then nobody may be told the wrong words.
    #[tokio::test]
    async fn what_a_page_has_said_is_believed_only_as_long_as_the_things_on_it_say_the_same() {
        let stop = |id: u64| {
            let object = ObjectRef { pid: 7, id, is_app: false };
            let told = Element { label: format!("Line {id}"), traits: traits::TEXT | traits::WEB, frame: Rect { x: 0.0, y: 0.0, width: 100.0, height: 20.0 }, ..blank(object) };
            Stop { object, letters: 7, frame: Some(told.frame), told: Some(told) }
        };
        for (name, questions) in [("Line", 2 + CHECKED), ("Row", 2 + CHECKED + 400)] {
            let lines = Lines { name, asked: 0.into() };
            let page = read_these(&lines, ObjectRef { pid: 7, id: 1, is_app: true }, (100..500).map(stop).collect()).await.expect("a page");
            let said: Vec<String> = page.elements.iter().skip(1).map(|element| element.label.clone()).collect();
            assert_eq!(said, (100..500).map(|id| format!("{name} {id}")).collect::<Vec<_>>());
            assert_eq!(lines.asked.into_inner(), questions);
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
