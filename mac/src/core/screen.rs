//! A screen as the model reads it: a short numbered list.

use std::collections::{HashMap, HashSet};

use crate::ax::{self, Element, ObjectRef, Rect, Skeleton, traits};

use super::numbers::Noted;
use super::words::fold;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Button,
    Text,
    Title,
    Field,
    Password,
    Search,
    Switch,
    Slider,
    Wheel,
    Stepper,
    Link,
    Tab,
    Image,
    Icon,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Text => "text",
            Self::Title => "title",
            Self::Field => "field",
            Self::Password => "password",
            Self::Search => "search",
            Self::Switch => "switch",
            Self::Slider => "slider",
            Self::Wheel => "wheel",
            Self::Stepper => "stepper",
            Self::Link => "link",
            Self::Tab => "tab",
            Self::Image => "image",
            Self::Icon => "icon",
        }
    }

    /// Nothing happens when it is pressed.
    pub fn is_passive(self) -> bool {
        matches!(self, Self::Text | Self::Title | Self::Image)
    }

    pub fn takes_text(self) -> bool {
        matches!(self, Self::Field | Self::Password | Self::Search)
    }

    pub fn takes_value(self) -> bool {
        matches!(self, Self::Switch | Self::Slider | Self::Wheel | Self::Stepper)
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub object: ObjectRef,
    pub role: Role,
    /// Enough of its name and of its value to tell what it is.
    pub label: String,
    pub value: String,
    /// Both in full, where they are longer than that.
    pub whole: Option<(String, String)>,
    pub is_selected: bool,
    pub is_enabled: bool,
    pub is_focused: bool,
    /// It stands on a web page, whichever app shows that. An app on the phone that is older does not say so.
    #[serde(default)]
    pub is_web: bool,
    /// What it is in a form of the web.
    #[serde(default)]
    pub control: Option<Control>,
    pub frame: Rect,
}

/// What a page of the web asks with, as far as iOS tells it apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Control {
    /// One of several answers. To press it marks it, and pressed once more it stays so.
    Answer,
    /// It is ticked or not, by itself. Pressed once more it is as it was.
    Box,
    /// It shows what is chosen, and pressed it opens what there is to choose. iOS tells a button that opens a menu or a dialog just the same, but for what is chosen: "Pay now" may be one
    /// (simulator with iOS 27.2, 2026-12-31).
    List,
}

impl Item {
    pub fn can_be_ticked(&self) -> bool {
        matches!(self.control, Some(Control::Answer | Control::Box))
    }

    /// Its name and its value in full, for whoever looks for words in them.
    pub fn text(&self) -> String {
        format!("{} {}", self.full_label(), self.full_value())
    }

    pub fn full_value(&self) -> &str {
        self.whole.as_ref().map_or(&self.value, |(_, value)| value)
    }

    pub fn full_label(&self) -> &str {
        self.whole.as_ref().map_or(&self.label, |(label, _)| label)
    }
}

/// What the phone calls its home screen, and what is in front while iOS itself asks something.
pub const HOME_SCREEN: &str = "com.apple.springboard";

#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Screen {
    pub app: String,
    pub bundle_id: String,
    pub frame: Rect,
    /// What the keyboard's Return key says, while a keyboard is up.
    pub return_key: Option<String>,
    /// Where the keyboard begins, in points from the top, while it is up.
    #[serde(default)]
    pub keyboard_top: Option<f64>,
    /// The return key itself, to press it.
    pub return_object: Option<ObjectRef>,
    pub is_loading: bool,
    /// Safari shows the cross with which a page is stopped that is still on its way. What stands there may be the page before, or only a part of this one. An app from before 2027 does not tell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_on_its_way: bool,
    /// There is a field for a password or code on it.
    pub has_secret: bool,
    /// A card or account number or a code was cut out of its texts, so a picture of it would show what the list hides.
    /// A phone with an app from before 2026-12-27 does not say.
    #[serde(default)]
    pub has_masked_number: bool,
    /// The account numbers that were cut out of it, by mask and handle. A phone with an app from before does not tell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub numbers: Vec<Noted>,
    pub back: Option<ObjectRef>,
    pub items: Vec<Item>,
    /// How the page is built, for whoever reads it again.
    pub skeleton: Skeleton,
}

/// `XCUIElementType` numbers.
mod kind {
    pub const BUTTON: i64 = 9;
    pub const KEYBOARD: i64 = 19;
    pub const KEY: i64 = 20;
    pub const SLIDER: i64 = 33;
    pub const SPINNER: i64 = 36;
    pub const WHEEL: i64 = 39;
    pub const SWITCH: i64 = 40;
    pub const TOGGLE: i64 = 41;
    pub const LINK: i64 = 42;
    pub const IMAGE: i64 = 43;
    pub const ICON: i64 = 44;
    pub const SEARCH: i64 = 45;
    pub const TEXT: i64 = 48;
    pub const FIELD: i64 = 49;
    pub const PASSWORD: i64 = 50;
    pub const TEXT_VIEW: i64 = 52;
    pub const STEPPER: i64 = 79;
    pub const TAB: i64 = 80;
}

/// A heading of a web page that is a link or a button, too: a headline that leads to its story, a question that opens its answer. WebKit gives it the traits of both
/// (`_accessibilityTraitsFromAncestors`) and the level of the heading for a value.
fn leads_somewhere(heading: &Element) -> bool {
    heading.has(traits::LINK) || heading.has(traits::WEB) && heading.has(traits::BUTTON)
}

fn role(element: &Element) -> Option<Role> {
    // a text that can be moved but not written, such as what a page of the web asks (`confirm`); one that can be written has `textEntry` (github.com/cashapp/AccessibilitySnapshot)
    let is_only_read = element.has(traits::TEXT) && !element.has(traits::TEXT_FIELD);
    Some(match element.kind {
        kind::TEXT_VIEW if is_only_read => Role::Text,
        kind::FIELD | kind::TEXT_VIEW => Role::Field,
        kind::PASSWORD => Role::Password,
        kind::SEARCH => Role::Search,
        kind::SWITCH | kind::TOGGLE => Role::Switch,
        kind::SLIDER => Role::Slider,
        kind::WHEEL => Role::Wheel,
        kind::STEPPER => Role::Stepper,
        kind::TAB => Role::Tab,
        kind::ICON => Role::Icon,
        _ if element.has(traits::SWITCH) => Role::Switch,
        _ if element.has(traits::SEARCH_FIELD) => Role::Search,
        _ if element.has(traits::TEXT_FIELD) => Role::Field,
        _ if element.has(traits::TAB) => Role::Tab,
        _ if element.has(traits::HEADER) && !leads_somewhere(element) => Role::Title,
        kind::LINK => Role::Link,
        _ if element.has(traits::LINK) => Role::Link,
        kind::BUTTON => Role::Button,
        _ if element.has(traits::ADJUSTABLE) => Role::Wheel,
        _ if element.has(traits::BUTTON) => Role::Button,
        kind::TEXT => Role::Text,
        kind::IMAGE => Role::Image,
        _ if element.has(traits::TEXT) => Role::Text,
        _ if element.has(traits::IMAGE) => Role::Image,
        // a number may be asked for, a dot is not
        0 if ax::is_mark(&element.label, &element.value, element.traits) => return element.label.contains(char::is_alphanumeric).then_some(Role::Text),
        // a cell or custom view that VoiceOver reads out
        _ if !element.label.is_empty() || !element.value.is_empty() => Role::Button,
        _ => return None,
    })
}

const LONGEST_LABEL: usize = 90;
const LONGEST_VALUE: usize = 80;
/// A text is kept to here, to be read, to be answered with or to be found again word by word. A note or a mail can be one element, whole.
const LONGEST_TEXT: usize = 20_000;
/// So much of a long text the model sees when it looks.
const SHOWN: usize = 600;
/// On a page with more than this of long texts it sees only their beginnings, or it would read for seconds.
const MOST_SHOWN: usize = 6000;

/// What a page says of itself while it has nothing else to say yet.
const LOADING: [&str; 4] = [" yukleniyor ", " lutfen bekleyin ", " loading ", " ladataan "];

/// The cross beside the address of Safari, with which a page is stopped that is still on its way. Once it is there an arrow stands in its place, "yenile": both are called what Apple's
/// symbols are called (on the phone, 2026-12-31).
const CROSS: [&str; 2] = [" kapat ", " close "];

/// Whether this is a browser that has nothing of its page yet. Its bars are there at once and hold still, for half a second at home and for two now and then.
pub fn is_without_its_page(screen: &Screen) -> bool {
    let is_in_bar = |names: &[&str]| screen.items.iter().any(|item| names.contains(&fold(&item.label).as_str()));
    let is_on_its_way = || screen.is_on_its_way || is_in_bar(&CROSS) && is_in_bar(&[" adres ", " address "]);
    super::guard::is_browser(&screen.bundle_id) && !screen.items.iter().any(|item| item.is_web) && is_on_its_way()
}

/// A page of the web of which nothing is there yet but its name. That was taken for a button, and for all there is (a simulator with a slow server, 2026-12-31).
fn only_its_name<'a>(things: impl Iterator<Item = &'a Element>) -> Option<ObjectRef> {
    const PLAIN: u64 = traits::WEB | traits::SCROLLABLE | traits::TEXT_OPERATIONS;
    let mut of_the_page = things.filter(|element| element.has(traits::WEB));
    let first = of_the_page.next().filter(|element| element.kind == 0 && element.traits & !PLAIN == 0 && element.value.is_empty())?;
    of_the_page.next().is_none().then_some(first.object)
}

/// Turns the elements of the app in front, its root first, into the list. `app` is its name.
pub fn encode(app: &str, elements: &[Element]) -> Screen {
    let frame = elements.first().map(|root| root.frame).unwrap_or_default();
    let keyboard = keyboard_top(elements);
    let is_key = |element: &Element| keyboard.is_some_and(|top| element.frame.center().1 >= top);
    let is_visible = |element: &Element| element.frame.width > 1.0 && element.frame.height > 1.0 && frame.contains(element.frame.center());
    let return_key = elements.iter().find(|element| is_key(element) && is_return_key(element));
    let is_on_its_way = elements.iter().any(|element| element.identifier == "StopButton" && is_visible(element));
    let things = || elements.iter().skip(1).filter(|element| element.children.is_empty() && is_visible(element) && !is_key(element));
    let nothing_yet = if is_on_its_way { only_its_name(things()) } else { None };
    let mut items: Vec<Item> = Vec::new();
    for element in things().filter(|element| Some(element.object) != nothing_yet) {
        let Some(role) = role(element) else { continue };
        let item = item(element, role);
        let is_nameless = item.label.is_empty() && item.value.is_empty();
        let is_repeat = items.iter().any(|known| known.label == item.label && known.role == item.role && known.frame == item.frame);
        // a picture without a name says nothing, a button without one may still be the way on
        if is_repeat || (is_nameless && item.role.is_passive()) {
            continue;
        }
        items.push(item);
    }
    Screen {
        skeleton: Skeleton::of(elements),
        app: app.to_owned(),
        bundle_id: String::new(),
        frame,
        return_key: keyboard.map(|_| return_key.map(|key| key.label.clone()).unwrap_or_default()),
        keyboard_top: keyboard,
        return_object: return_key.map(|key| key.object),
        has_secret: false,
        has_masked_number: false,
        numbers: Vec::new(),
        is_loading: elements.iter().any(|element| is_visible(element) && (element.kind == kind::SPINNER || LOADING.contains(&fold(&element.label).as_str()))),
        is_on_its_way,
        back: elements.iter().find(|element| is_way_back(element) && !element.has(traits::DISABLED) && is_visible(element)).map(|element| element.object),
        items,
    }
}

/// The button that leads to the page before. The one of Safari does not say so in its traits but in its name for programs, and a press on it brings that page in 0.13 s (iOS 27.2, 2026-12-31).
fn is_way_back(element: &Element) -> bool {
    element.has(traits::BACK_BUTTON) || element.identifier == "BackButton"
}

/// Whether a browser says that there is no page before this one.
pub fn is_first_page(screen: &Screen) -> bool {
    let is_back = |item: &Item| item.role == Role::Button && !item.is_web && PURPOSES[3].contains(&fold(&item.label).trim());
    super::guard::is_browser(&screen.bundle_id) && screen.items.iter().any(|item| is_back(item) && !item.is_enabled)
}

fn item(element: &Element, role: Role) -> Item {
    let is_level = element.has(traits::HEADER) && leads_somewhere(element) && element.value.len() == 1;
    let value = if is_level || element.value == element.placeholder { "" } else { &element.value };
    let label = [&element.label, &element.placeholder].into_iter().find(|name| !name.trim().is_empty());
    // an empty field shows its hint as its value
    let (label, value) = match label {
        Some(label) => (label.as_str(), value),
        None if role == Role::Text || role.takes_text() && !element.is_focused => (value, ""),
        None => ("", value),
    };
    // nothing but a name, as a choice of a list on a page has it
    let label = if element.has(traits::WEB) && role == Role::Button && !element.has(traits::BUTTON) { said_once(label) } else { label };
    Item {
        object: element.object,
        role,
        whole: whole(label, if value == label { "" } else { value }),
        label: one_line(label, LONGEST_LABEL),
        value: if value == label { String::new() } else { one_line(value, LONGEST_VALUE) },
        is_selected: element.has(traits::SELECTED),
        is_enabled: !element.has(traits::DISABLED),
        is_focused: element.is_focused,
        is_web: element.has(traits::WEB),
        control: control(element, role),
        frame: element.frame,
    }
}

/// The words of a choice are its title and its description on a page of the web, and WebKit puts both together: "Red, Red".
fn said_once(label: &str) -> &str {
    let half = label.len().saturating_sub(2) / 2;
    match (label.get(..half), label.get(half..half + 2), label.get(half + 2..)) {
        (Some(title), Some(", "), Some(description)) if !title.is_empty() && title == description => title,
        _ => label,
    }
}

/// Everything from the top of the keys down belongs to the keyboard.
fn keyboard_top(elements: &[Element]) -> Option<f64> {
    let keys = elements.iter().filter(|element| element.kind == kind::KEY && element.frame.height > 1.0);
    let tops: Vec<f64> = keys.map(|key| key.frame.y).collect();
    let whole = elements.iter().find(|element| element.kind == kind::KEYBOARD && element.frame.height > 1.0).map(|board| board.frame.y);
    // a lone "key" is a widget that calls itself one
    if tops.len() < 8 { whole } else { tops.into_iter().reduce(f64::min) }
}

fn is_return_key(element: &Element) -> bool {
    matches!(element.identifier.to_lowercase().as_str(), "return" | "go" | "search" | "send" | "done" | "next" | "join" | "continue" | "route")
}

fn whole(label: &str, value: &str) -> Option<(String, String)> {
    let kept = |text: &str| {
        let text = one_line(text, usize::MAX);
        match shown(&text, LONGEST_TEXT) {
            (kept, 0) => kept,
            (kept, missing) => kept + &more(missing),
        }
    };
    let (label, value) = (kept(label), kept(value));
    (label.chars().count() > LONGEST_LABEL || value.chars().count() > LONGEST_VALUE).then_some((label, value))
}

/// iOS reads "102,77 GB" out as "102, 77 GB", which nobody writes into a note like that.
fn is_split_number(words: &[&str], at: usize) -> bool {
    let is_number = |text: &str| !text.is_empty() && text.chars().all(|letter| letter.is_ascii_digit() || letter == '.');
    let unit = words.get(at + 2).map(|word| word.trim_end_matches([',', '.']));
    words[at].strip_suffix(',').is_some_and(is_number) && words.get(at + 1).is_some_and(|word| word.len() <= 2 && is_number(word)) && matches!(unit, Some("GB" | "MB" | "KB" | "TB"))
}

fn one_line(text: &str, limit: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = words.iter().enumerate().fold(String::new(), |line, (at, word)| {
        let is_joined = at == 0 || is_split_number(&words, at - 1);
        if is_joined { line + word } else { line + " " + word }
    });
    line.chars().take(limit).collect()
}

/// The exact text the model reads.
pub fn render(screen: &Screen) -> String {
    let mut text = format!("app \"{}\"", screen.app);
    if let Some(key) = &screen.return_key {
        text += &format!(", keyboard up, enter means \"{key}\"");
    }
    if screen.is_loading {
        text += ", still loading";
    }
    if screen.items.is_empty() {
        text += ", nothing readable";
    }
    let most = most_seen(screen);
    for (index, item) in screen.items.iter().enumerate() {
        text += &format!("\n{} {}", index + 1, line(item, screen, most));
    }
    text
}

/// So many letters of a label and of a value are written.
#[derive(Clone, Copy)]
struct Most {
    label: usize,
    value: usize,
}

const WHOLE: Most = Most { label: usize::MAX, value: usize::MAX };
const BEGINNING: Most = Most { label: SHOWN, value: SHOWN };

/// How much of the long texts of this page whoever looks at it sees.
fn most_seen(screen: &Screen) -> Most {
    let long: usize = screen.items.iter().filter_map(|item| item.whole.as_ref()).map(|(label, value)| label.len().min(SHOWN) + value.len().min(SHOWN)).sum();
    if long <= MOST_SHOWN { BEGINNING } else { Most { label: LONGEST_LABEL, value: LONGEST_VALUE } }
}

/// One item as the model reads it. A text that is cut says how much of it is missing.
fn line(item: &Item, screen: &Screen, most: Most) -> String {
    let (label, value) = item.whole.as_ref().map_or((&item.label, &item.value), |(label, value)| (label, value));
    let ((label, of_label), (value, of_value)) = (shown(label, most.label), shown(value, most.value));
    let cut = |missing: usize| if missing == 0 { String::new() } else { more(missing) };
    let name = if label.is_empty() { format!("without a name ({})", place(item, screen)) } else { format!("\"{label}\"{}", cut(of_label)) };
    let value = if value.is_empty() { value } else { format!(" = {value}{}", cut(of_value)) };
    let state = [(item.is_selected, ", selected"), (!item.is_enabled, ", disabled")].into_iter().filter(|(is_so, _)| *is_so).map(|(_, word)| word).collect::<String>();
    format!("{} {name}{value}{state}", item.role.name())
}

fn said(screen: &Screen) -> impl Iterator<Item = &Item> {
    screen.items.iter().filter(|item| !(item.label.is_empty() && item.value.is_empty()))
}

/// All that stands on a page, line by line and every text whole, for whoever reads it.
pub fn lines(screen: &Screen) -> Vec<String> {
    said(screen).map(|item| line(item, screen, WHOLE)).collect()
}

/// So many letters of what a line of a page has beside the screen are told.
const LONGEST_SIDE: usize = 800;

/// The same of a page as if it stood on the screen as a whole, but only what is new. What lies to the right of a screen of this width is told in one line with the first thing of its row: of a table
/// that is what the row is about.
pub fn lines_beyond(items: &[Item], width: f64, is_new: impl Fn(&Item) -> bool) -> Vec<String> {
    let is_beside = |item: &Item| item.frame.center().0 > width;
    let shares_a_line = |one: &Item, other: &Item| (one.frame.y - other.frame.y).abs() < NEAR || (one.frame.center().1 - other.frame.center().1).abs() < NEAR;
    let page = Screen::default();
    let told: Vec<&Item> = items.iter().filter(|item| !(item.label.is_empty() && item.value.is_empty())).collect();
    let of_a_row = |row: &[&Item]| {
        // what is as high as the row is rather of it than what happens to stand beside it
        let from_the_left = |item: &&&Item| ((item.frame.height - row[0].frame.height).abs() >= NEAR, item.frame.x);
        let first = told.iter().filter(|item| !is_beside(item) && shares_a_line(item, row[0])).min_by(|one, other| from_the_left(one).partial_cmp(&from_the_left(other)).unwrap_or(std::cmp::Ordering::Equal));
        let said: Vec<String> = row.iter().enumerate().map(|(at, item)| {
            let whole = line(item, &page, BEGINNING);
            // a role is said once for all that have the same
            let is_as_before = at > 0 && row[at - 1].role == item.role;
            whole.strip_prefix(item.role.name()).filter(|_| is_as_before).map(|rest| rest.trim_start().to_owned()).unwrap_or(whole)
        }).collect();
        let fits = said.iter().scan(0, |letters, text| {
            *letters += text.len();
            Some(*letters)
        }).take_while(|letters| *letters <= LONGEST_SIDE).count().max(1);
        let more = if fits == said.len() { String::new() } else { format!(", and {} more", said.len() - fits) };
        let of = first.map_or("it".to_owned(), |first| format!("the line of \"{}\"", if first.label.is_empty() { &first.value } else { &first.label }));
        format!("{of} goes on to the right: {}{more}", said[..fits].join(", "))
    };
    let is_new_beside = |item: &Item| is_beside(item) && is_new(item);
    told.chunk_by(|one, other| is_new_beside(one) && is_new_beside(other)).filter(|row| is_new(row[0])).map(|row| if is_beside(row[0]) { of_a_row(row) } else { line(row[0], &page, WHOLE) }).collect()
}

/// The same with long texts cut, for whoever only has to know the page again.
pub fn glimpsed(screen: &Screen) -> Vec<String> {
    said(screen).map(|item| line(item, screen, BEGINNING)).collect()
}

/// The lines of which [`render`] showed only a part, whole.
pub fn cut_lines(screen: &Screen) -> Vec<String> {
    let most = most_seen(screen);
    said(screen).filter(|item| line(item, screen, most) != line(item, screen, WHOLE)).map(|item| line(item, screen, WHOLE)).collect()
}

/// So far apart two ways may be, in points, and still be the same one.
const NEAR: f64 = 3.0;

/// What stands on a page now that it was moved and did not stand on it before, line by line, and whether the two
/// readings share a line that moved. Without a shared line the page went on by more than a screen, so lines between
/// them may have been skipped unseen. What is written twice was moved together with its neighbours or is something
/// else, so the way they moved tells one from the other.
pub fn came(before: &Screen, now: &Screen) -> (Vec<String>, bool) {
    // where each line stood, by what it says
    let mut stood: HashMap<(Role, &str, &str), Vec<f64>> = HashMap::new();
    for old in &before.items {
        stood.entry((old.role, &old.label, &old.value)).or_default().push(old.frame.y);
    }
    let moves = |item: &Item| stood.get(&(item.role, item.label.as_str(), item.value.as_str())).map_or_else(Vec::new, |places| places.iter().map(|y| y - item.frame.y).collect::<Vec<_>>());
    // the bars above and below stay where they are
    let moving: Vec<(&Item, Vec<f64>)> = now.items.iter().map(|item| (item, moves(item))).filter(|(_, moves)| !moves.iter().any(|by| by.abs() < NEAR)).collect();
    let moved = most_shared(&moving);
    let is_new = |moves: &[f64]| moved.is_none_or(|by| !moves.iter().any(|other| (other - by).abs() < NEAR));
    // nothing moved, or a line that moved is shared: either way nothing was skipped unseen
    let overlaps = moving.is_empty() || moved.is_some();
    (moving.iter().filter(|(item, moves)| is_new(moves) && !(item.label.is_empty() && item.value.is_empty())).map(|(item, _)| line(item, now, WHOLE)).collect(), overlaps)
}

/// The way that most lines can have gone, of several with as many the one named last. A list whose buttons are all called
/// alike names as many ways as it has rows for every row, so the lines are not asked about each way one by one: the ways
/// are gone through from the shortest on, and only counted is who comes within reach and who is left behind.
fn most_shared(moving: &[(&Item, Vec<f64>)]) -> Option<f64> {
    let named = || moving.iter().enumerate().flat_map(|(line, (_, ways))| ways.iter().map(move |by| (*by, line)));
    // a place that is no number is near to none
    let mut ways: Vec<(f64, usize, usize)> = named().enumerate().filter(|(_, (by, _))| by.is_finite()).map(|(at, (by, line))| (by, at, line)).collect();
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));
    // how many ways of each line are within reach, and of how many lines there is one
    let (mut of_line, mut lines, mut from, mut to) = (vec![0_usize; moving.len()], 0, 0, 0);
    let mut most: Option<((usize, usize), f64)> = None;
    for &(by, at, _) in &ways {
        while to < ways.len() && ways[to].0 - by < NEAR {
            let line = ways[to].2;
            lines += usize::from(of_line[line] == 0);
            of_line[line] += 1;
            to += 1;
        }
        while ways[from].0 - by <= -NEAR {
            let line = ways[from].2;
            of_line[line] -= 1;
            lines -= usize::from(of_line[line] == 0);
            from += 1;
        }
        if most.is_none_or(|(best, _)| (lines, at) > best) {
            most = Some(((lines, at), by));
        }
    }
    most.map(|(_, by)| by).or_else(|| named().last().map(|(by, _)| by))
}

/// The first `limit` letters, and how many follow them.
fn shown(text: &str, limit: usize) -> (String, usize) {
    match text.char_indices().nth(limit) {
        None => (text.to_owned(), 0),
        Some((end, _)) => (text[..end].trim_end().to_owned(), text[end..].chars().count()),
    }
}

/// Stands behind a text that was cut.
fn more(missing: usize) -> String {
    format!(" [{missing} more letters]")
}

fn place(item: &Item, screen: &Screen) -> String {
    let (x, y) = item.frame.center();
    let part = |at: f64, size: f64, names: [&'static str; 3]| names[((at / size.max(1.0) * 3.0) as usize).min(2)];
    format!("{} {}", part(y, screen.frame.height, ["top", "middle", "bottom"]), part(x, screen.frame.width, ["left", "center", "right"]))
}

fn control(element: &Element, role: Role) -> Option<Control> {
    match () {
        () if !element.has(traits::WEB) => None,
        () if element.has(traits::RADIO) => Some(Control::Answer),
        () if role == Role::Switch => Some(Control::Box),
        () if element.has(traits::POPUP) && !element.value.is_empty() => Some(Control::List),
        () => None,
    }
}

/// The same thing on a newer reading of the screen, because pages move while the model thinks.
pub fn relocate<'a>(wanted: &Item, screen: &'a Screen) -> Option<&'a Item> {
    let distance = |item: &Item| {
        let ((x1, y1), (x2, y2)) = (item.frame.center(), wanted.frame.center());
        (x1 - x2).hypot(y1 - y2)
    };
    let alike = screen.items.iter().filter(|item| item.role == wanted.role && item.label == wanted.label);
    alike.min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// The same answer or box on a newer reading of its page, under the same question: "Yes" stands under each of them, and some pages go on to the next one by themselves.
pub fn same_tick<'a>(wanted: &Item, before: &Screen, now: &'a Screen) -> Option<&'a Item> {
    let asked = question(wanted, before);
    let alike = Screen { items: now.items.iter().filter(|item| item.can_be_ticked() && question(item, now) == asked).cloned().collect(), ..Screen::default() };
    let object = relocate(wanted, &alike)?.object;
    now.items.iter().find(|item| item.object == object)
}

/// What stands before the answers to which this one belongs. What only counts them, such as "B)", is no question.
fn question<'a>(answer: &Item, screen: &'a Screen) -> Option<&'a str> {
    let at = screen.items.iter().position(|item| item.object == answer.object)?;
    let is_answer = |label: &str| screen.items.iter().any(|item| item.can_be_ticked() && item.label == label);
    screen.items[..at].iter().rev().map(|item| item.label.as_str()).find(|label| label.chars().filter(|c| c.is_alphanumeric()).count() > 1 && !is_answer(label))
}

/// What can be pressed and is out of sight, because the page was moved from `before` to `now`. `out`: what was so until then.
pub fn out_of_sight(out: &[Item], before: &Screen, now: &Screen) -> Vec<Item> {
    let is_on = |screen: &Screen, item: &Item| screen.items.iter().any(|other| other.object == item.object);
    let left = before.items.iter().filter(|item| !item.role.is_passive() && !item.label.is_empty());
    left.chain(out.iter().filter(|item| !is_on(before, item))).filter(|item| !is_on(now, item)).cloned().collect()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found<'a> {
    One(&'a Item),
    None,
    /// Different things fit equally well.
    Several(Vec<&'a Item>),
}

/// Finds something to press by the name the model expects it to have. A mere text counts only if it says exactly that.
pub fn find_to_press<'a>(name: &str, screen: &'a Screen) -> Found<'a> {
    let is_search = PURPOSES[0].contains(&fold(name).trim());
    let found = best(screen, |item| {
        let fit = fit(name, item);
        // of a heading and a row with the same words, the row is meant, but not a box that is called like one word of the heading
        match fit {
            _ if item.role.is_passive() => if fit >= EXACT { 3 } else { 0 },
            _ if is_search && is_call(&item.label) => 0,
            ALIKE if says_more(name, &item.label) => 0,
            fit => fit * 2,
        }
    });
    match found {
        Found::None => by_purpose(name, screen),
        Found::One(item) => rows_like(item, screen).map_or(Found::One(item), Found::Several),
        found => found,
    }
}

/// "Ara" alone searches, but a button in a chat calls somebody with the same word.
fn is_call(label: &str) -> bool {
    [" goruntulu ara ", " sesli ara ", " acil ara "].iter().any(|call| fold(label).contains(call))
}

/// The one thing with the words of a name in another order. "Ali Mehmet" may be somebody else than "Mehmet Ali", so it counts only where the
/// name itself is nowhere.
pub fn find_in_other_order<'a>(name: &str, screen: &'a Screen) -> Option<&'a Item> {
    let mut fitting = screen.items.iter().filter(|item| !item.role.is_passive() && is_in_other_order(name, &item.label));
    fitting.next().filter(|_| fitting.next().is_none())
}

/// "Kapıcı Hasan" is "Hasan Kapıcı". What a row says after its name does not count.
fn is_in_other_order(name: &str, label: &str) -> bool {
    let sorted = |text: &str| {
        let mut words: Vec<String> = fold(text).split_whitespace().map(str::to_owned).collect();
        words.sort_unstable();
        words
    };
    let wanted = sorted(name);
    wanted.len() > 1 && label.split(',').next().is_some_and(|label| sorted(label) == wanted)
}

/// All buttons of this name, if one stands below the other: then each belongs to a row of its own, such as "Uzat" to every book, and
/// the name does not tell which is meant.
fn rows_like<'a>(item: &Item, screen: &'a Screen) -> Option<Vec<&'a Item>> {
    let is_near = |a: f64, b: f64| (a - b).abs() < 1.0;
    let is_like = |other: &&Item| other.role == Role::Button && other.label == item.label && is_near(other.frame.x, item.frame.x) && is_near(other.frame.width, item.frame.width) && is_near(other.frame.height, item.frame.height);
    let alike: Vec<&Item> = screen.items.iter().filter(is_like).collect();
    let is_below = alike.first().zip(alike.last()).is_some_and(|(first, last)| last.frame.y >= first.frame.y + first.frame.height);
    (item.role == Role::Button && !item.label.is_empty() && is_below).then_some(alike)
}

/// Controls every app has and names in its own way or language.
const PURPOSES: [&[&str]; 4] = [&["ara", "arama", "arayin", "search", "find"], &["kapat", "close", "dismiss"], &["bitti", "tamam", "done", "ok"], &["geri", "back"]];

/// What closes a sheet without keeping or throwing away anything.
pub fn closing(screen: &Screen) -> Option<ObjectRef> {
    let is_on_top = |item: &Item| item.frame.center().1 < screen.frame.height / 4.0;
    // since iOS 26 a search stands at the lower edge, and an app that was left in it opens in it again
    let is_beside_search = |item: &Item| screen.items.iter().any(|field| field.role == Role::Search && (field.frame.center().1 - item.frame.center().1).abs() < field.frame.height.max(30.0));
    screen.items.iter().find(|item| item.role == Role::Button && item.is_enabled && (is_on_top(item) || is_beside_search(item)) && ["kapat", "close"].contains(&fold(&item.label).trim())).map(|item| item.object)
}

/// Finds the search field or the search tab whatever it is called, and "Kapat" where it says "Close".
fn by_purpose<'a>(name: &str, screen: &'a Screen) -> Found<'a> {
    let wanted = fold(name);
    let Some(purpose) = PURPOSES.iter().find(|purpose| wanted.split_whitespace().any(|word| purpose.contains(&word))) else { return Found::None };
    let is_search = purpose.contains(&"ara");
    // "Kapat" alone means the control, "Mikrofonu Kapat" does not
    if !is_search && wanted.split_whitespace().count() > 1 {
        return Found::None;
    }
    best(screen, |item| {
        let label = fold(&item.label);
        match item.role {
            Role::Search if is_search => 3,
            role if role.is_passive() || role.takes_text() => 0,
            _ if label.split_whitespace().count() == 1 && purpose.contains(&label.trim()) => 2,
            _ => 0,
        }
    })
}

pub fn find_to_read<'a>(name: &str, screen: &'a Screen) -> Found<'a> {
    best(screen, |item| fit(name, item) * 2 + i32::from(fit(name, item) > 0 && !item.value.is_empty()))
}

/// What can be pressed and has more than half of the longer words of this name, which is somewhere else or misread: "D Kulağı temiz bir bezle kapatılır" was "C Kulağı temiz ...".
pub fn nearest<'a>(name: &str, items: impl Iterator<Item = &'a Item>) -> Option<&'a Item> {
    let words = |text: &str| fold(text).split_whitespace().filter(|word| word.len() > 2).map(str::to_owned).collect::<HashSet<String>>();
    let wanted = words(name);
    let shared = |item: &Item| words(&item.label).intersection(&wanted).count();
    // of several the first
    let best = items.filter(|item| !item.role.is_passive()).map(|item| (shared(item), item)).reduce(|best, other| if other.0 > best.0 { other } else { best });
    best.filter(|(count, _)| wanted.len() > 1 && count * 2 > wanted.len()).map(|(_, item)| item)
}

/// Whether a name says exactly what stands on an item, and not only something like it. A long one is the same by its whole length, too.
pub fn is_named(item: &Item, name: &str) -> bool {
    fit(name, item) >= EXACT || item.whole.as_ref().is_some_and(|(label, _)| fold(label) == fold(name))
}

/// Whether an item begins with a name, as the row of a talk or a button with a number behind it does.
pub fn begins_with(item: &Item, name: &str) -> bool {
    let (wanted, label) = (fold(name), fold(&item.label));
    !wanted.trim().is_empty() && label.starts_with(&wanted)
}

const EXACT: i32 = 5;
/// The same words with other endings.
const ALIKE: i32 = 2;

/// "Sepete Ekle" does something else than "Sepetim", although both begin with the cart. What a row says after its name, such as how many there are, does not count.
fn says_more(name: &str, label: &str) -> bool {
    let count = |text: &str| fold(text).split_whitespace().count();
    label.split(|c: char| c == ',' || c.is_ascii_digit()).next().is_some_and(|label| count(label) > count(name))
}

/// How well a name fits an item: 0 is not at all.
fn fit(name: &str, item: &Item) -> i32 {
    let (wanted, label) = (fold(name), fold(&item.label));
    if wanted.trim().is_empty() || label.trim().is_empty() {
        0
    } else if label == wanted || item.whole.as_ref().is_some_and(|(whole, _)| fold(whole) == wanted) {
        // a long one is written as it was read, and the list keeps only its beginning
        EXACT + 1
    } else if fold(&format!("{} {}", item.label, item.value)) == wanted {
        EXACT
    } else if label.starts_with(&wanted) {
        4
    } else if label.contains(&wanted) {
        3
    } else if words_alike(&wanted, &label) {
        ALIKE
    } else if label.trim().len() >= 4 && wanted.contains(&label) {
        1
    } else {
        0
    }
}

/// "veriler" of "veri", "notlarım" of "not".
fn is_plural(many: &str, one: &str) -> bool {
    one.len() > 2 && many.strip_prefix(one).is_some_and(|ending| ending.starts_with("ler") || ending.starts_with("lar"))
}

/// Whether every wanted word begins like a word of the label, in the same order. Turkish says most things with
/// endings: "Arkaya Dokunma" means "Arkaya Dokun".
fn words_alike(wanted: &str, label: &str) -> bool {
    let alike = |a: &str, b: &str| {
        let common = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
        common >= 4 && common * 5 >= a.chars().count().max(b.chars().count()) * 3 || a == b || is_plural(a, b) || is_plural(b, a)
    };
    let mut words = label.split_whitespace();
    wanted.split_whitespace().all(|word| words.any(|other| alike(word, other)))
}

fn best(screen: &Screen, score: impl Fn(&Item) -> i32) -> Found<'_> {
    let top = screen.items.iter().map(&score).max().unwrap_or(0);
    let hits: Vec<&Item> = screen.items.iter().filter(|item| top > 0 && score(item) == top).collect();
    match hits[..] {
        [] => Found::None,
        [only] => Found::One(only),
        // things with the same name are the same to the model: the first one is meant
        [first, ..] if hits.iter().all(|item| fold(&item.label) == fold(&first.label)) => Found::One(first),
        _ => Found::Several(hits),
    }
}

/// Whether a wheel that shows `now` has reached `wanted`: "7 saat" is 7, but "25 Oca" is not "25 Ara".
pub fn has_reached(now: &str, wanted: &str) -> bool {
    let (now, wanted) = (fold(now), fold(wanted));
    let is_same = |a: &str, b: &str| match (a.parse::<i64>(), b.parse::<i64>()) {
        (Ok(a), Ok(b)) => a == b,
        (Err(_), Err(_)) => a.starts_with(b) || b.starts_with(a),
        _ => false,
    };
    let mut parts = now.split_whitespace();
    now == wanted || (!wanted.trim().is_empty() && wanted.split_whitespace().all(|word| parts.any(|part| is_same(part, word))))
}

/// Whether two readings show the same content, wherever it moved.
pub fn reads_the_same(a: &Screen, b: &Screen) -> bool {
    let content = |screen: &Screen| screen.items.iter().map(|item| (item.role, item.text(), item.is_selected, item.is_enabled)).collect::<Vec<_>>();
    a.app == b.app && a.return_key.is_some() == b.return_key.is_some() && content(a) == content(b)
}

/// Whether two readings with the same content have it in the same places. A page that slides reads the same while it is still on its way.
pub fn stands_the_same(a: &Screen, b: &Screen) -> bool {
    let is_near = |a: &Item, b: &Item| [a.frame.x - b.frame.x, a.frame.y - b.frame.y, a.frame.width - b.frame.width, a.frame.height - b.frame.height].iter().all(|by| by.abs() < 1.0);
    a.items.len() == b.items.len() && a.items.iter().zip(&b.items).all(|(a, b)| is_near(a, b))
}

/// Whether something other than a field speaks of one of these words.
pub fn mentions(screen: &Screen, words: &str) -> bool {
    let words = fold(words);
    let wanted: Vec<&str> = words.split_whitespace().filter(|word| word.len() >= 3).collect();
    wanted.is_empty() || screen.items.iter().filter(|item| !item.role.takes_text()).any(|item| {
        let label = fold(&item.label);
        wanted.iter().any(|word| label.contains(&format!(" {word}")))
    })
}

/// Whether the search of an app has these words in it already.
pub fn is_searched_for(screen: &Screen, words: &str) -> bool {
    let wanted = fold(words);
    let has_all = |text: &str| wanted.split_whitespace().all(|word| fold(text).contains(&format!(" {word}")));
    !wanted.trim().is_empty() && screen.items.iter().any(|item| item.role == Role::Search && has_all(&item.value))
}

/// The same, but for a few things that never stop changing, such as the names on a map or a clock that runs. On a page of less than ten things
/// one clock is already more than a few, so it counts as what it was before (`is_same_clock`).
pub fn reads_much_the_same(a: &Screen, b: &Screen) -> bool {
    let is_on = |item: &Item, screen: &Screen| screen.items.iter().any(|other| other.role == item.role && (other.label == item.label || is_same_clock(item, other)));
    let shared = a.items.iter().filter(|item| is_on(item, b)).count();
    a.app == b.app && a.return_key.is_some() == b.return_key.is_some() && shared * 10 >= a.items.len().max(b.items.len()) * 9
}

/// Whether nothing but a time is different in what two things of one kind say, at the same place: in a list that moves another row has another
/// time. Of what can be pressed something else has to be the same, too, for "18:00" and "19:00" are two buttons.
fn is_same_clock(a: &Item, b: &Item) -> bool {
    let ((x1, y1), (x2, y2)) = (a.frame.center(), b.frame.center());
    if (x1 - x2).hypot(y1 - y2) >= NEAR {
        return false;
    }
    let (rest, other) = (without_times(&a.label), without_times(&b.label));
    rest == other && rest != a.label && other != b.label && (a.role.is_passive() || !rest.is_empty())
}

/// A text without a clock that runs in it, or a countdown. Other numbers stay, for they may be all that tells one page of a course from the next.
pub fn without_times(text: &str) -> String {
    let is_time = |word: &&str| word.contains(':') && word.contains(|letter: char| letter.is_numeric());
    text.split_whitespace().filter(|word| !is_time(word)).collect::<Vec<_>>().join(" ")
}

/// The same but for its numbers: a time that runs or a count that goes down says nothing new.
pub fn reads_the_same_but_for_numbers(a: &Screen, b: &Screen) -> bool {
    let says = |screen: &Screen| screen.items.iter().map(|item| (item.role, without_numbers(&item.label), without_numbers(&item.value), item.is_enabled, item.is_selected)).collect::<Vec<_>>();
    a.app == b.app && says(a) == says(b)
}

fn without_numbers(text: &str) -> String {
    text.chars().filter(|c| !c.is_numeric()).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    use super::*;

    pub fn element(kind: i64, bits: u64, label: &str, value: &str, y: f64) -> Element {
        Element {
            parent: Some(0),
            depth: 1,
            label: label.into(),
            value: value.into(),
            frame: Rect { x: 20.0, y, width: 400.0, height: 50.0 },
            kind,
            traits: bits,
            ..crate::ax::blank(ObjectRef { pid: 1, id: y as u64, is_app: false })
        }
    }

    pub fn page(rows: &[(i64, u64, &str, &str)]) -> Screen {
        let mut root = element(1, 0, "Ayarlar", "", 0.0);
        root.frame = Rect { x: 0.0, y: 0.0, width: 440.0, height: 956.0 };
        let rows = rows.iter().enumerate().map(|(i, (kind, bits, label, value))| element(*kind, *bits, label, value, 100.0 + 60.0 * i as f64));
        encode("Ayarlar", &std::iter::once(root).chain(rows).collect::<Vec<_>>())
    }

    /// "Yes" stands under each question. On a page that has written everything anew it is looked for under its own, wherever that is now, and not where it was.
    #[test]
    fn an_answer_is_found_again_under_its_question_only() {
        let answer = |label: &'static str| (9, traits::WEB | traits::RADIO | traits::SWITCH, label, "0");
        let text = |label: &'static str| (48, traits::WEB, label, "");
        let first = [text("Is it red?"), answer("Yes"), answer("No")];
        let second = |question: &'static str| [text(question), text("A)"), answer("Yes"), text("Yes"), text("B)"), answer("No"), text("No")];
        let before = page(&[&first[..], &second("Is it round?")].concat());
        // what is said of the first answer pushes the second question down, so far that the first "Yes" is nearer now to where the second one was
        let anew = page(&[&first[..], &[text("Right!"); 5], &second("Is it round?")].concat());
        let gone_on = page(&[&first[..], &second("Is it heavy?")].concat());
        for wanted in before.items.iter().filter(|item| item.can_be_ticked()).skip(2) {
            let found = same_tick(wanted, &before, &anew).expect("it is there");
            assert!(found.label == wanted.label && found.frame.y == wanted.frame.y + 300.0, "{found:?}");
            assert_eq!(same_tick(wanted, &before, &gone_on), None);
        }
    }

    #[test]
    fn what_a_row_has_beside_the_screen_is_one_line() {
        let shop: Vec<Item> = (0..30).flat_map(|at| [(1, 100.0, format!("Lamp {at} of brass, with a shade")), (48, 160.0, format!("{at}.90 €"))].map(|(kind, y, label)| {
            let bits = if kind == 1 { traits::LINK } else { traits::TEXT };
            let element = Element { object: ObjectRef { pid: 1, id: at * 2 + u64::from(kind == 48), is_app: false }, frame: Rect { x: 16.0 + 150.0 * at as f64, y, width: 140.0, height: 20.0 }, ..element(kind, bits, &label, "", y) };
            item(&element, role(&element).expect("a role"))
        })).collect();
        let told = |is_new: &dyn Fn(&Item) -> bool| lines_beyond(&shop, 402.0, is_new);
        let lines = told(&|item| item.frame.x > 402.0);
        assert!(lines.len() == 1 && lines[0].starts_with(r#"the line of "Lamp 0 of brass, with a shade" goes on to the right: link "Lamp 3 of brass, with a shade", text "3.90 €", link "Lamp 4 "#), "{lines:?}");
        assert!(lines[0].ends_with(" more") && lines[0].len() < LONGEST_SIDE + 200, "{lines:?}");
        assert_eq!(told(&|item| item.frame.x < 402.0).len(), 6, "what stands on the screen has a line of its own");
    }

    /// What a page of the web asks was told as a field, as if somebody could write in it (Safari in a simulator, iOS 27.2, 2026-12-31).
    #[test]
    fn a_text_that_can_only_be_read_is_no_field() {
        let told = |bits: u64| page(&[(52, bits, "", "Remove it from the list?")]).items.remove(0);
        for (bits, role) in [(0x8022_0000_0040, Role::Text), (traits::TEXT_AREA | traits::TEXT_FIELD, Role::Field)] {
            let Item { role: known, label, value, .. } = told(bits);
            assert_eq!((known, label.as_str(), value.as_str()), (role, "Remove it from the list?", ""));
        }
    }

    #[test]
    fn a_search_at_the_lower_edge_can_be_closed() {
        let shown = |label: &str, y: f64| {
            let mut root = element(1, 0, "Notlar", "", 0.0);
            root.frame = Rect { x: 0.0, y: 0.0, width: 440.0, height: 956.0 };
            encode("Notlar", &[root, element(45, traits::SEARCH_FIELD, "Ara", "süt", 860.0), element(9, traits::BUTTON, label, "", y)])
        };
        assert!(closing(&shown("kapat", 861.0)).is_some());
        // what stands anywhere else may close something that nobody wants closed
        assert!(closing(&shown("kapat", 500.0)).is_none() && closing(&shown("Bitti", 861.0)).is_none());
    }

    /// On fewer than ten things one clock was more than a tenth of the page, so it never came to rest.
    #[test]
    fn a_clock_that_runs_keeps_no_short_page_from_its_rest() {
        const TEXT: i64 = 48;
        let others = ["Pause", "Cancel", "Sound", "Label", "Repeat", "Lap", "Reset", "Help"];
        let with = |clock: &str, others: &[&str]| page(&[&[(TEXT, 0, clock, "")][..], &others.iter().map(|name| (9, traits::BUTTON, *name, "")).collect::<Vec<_>>()].concat());
        for more in 0..=others.len() {
            for (before, after) in [("12:34:01", "12:34:02"), ("00:01", "00:02"), ("14:05", "14:06"), ("00:01,23", "00:01,31"), ("Kalan 02:59", "Kalan 02:58"), ("9:59", "10:00")] {
                let (a, b) = (with(before, &others[..more]), with(after, &others[..more]));
                assert!(reads_much_the_same(&a, &b) && !reads_the_same(&a, &b), "{before} with {more} more");
            }
            // what is no time is still something else, and so is a time that has only just come
            for (before, after) in [("3 left", "2 left"), ("%41", "%42"), ("Ready", "Done"), ("--:--", "03:20"), ("Loading", "03:20"), ("Kalan 02:59", "Geçen 02:58")] {
                assert!(!reads_much_the_same(&with(before, &others[..more]), &with(after, &others[..more])), "{before} with {more} more");
            }
        }
        // the clock runs, and something else has changed, come or gone
        let before = with("00:01", &["Pause", "Cancel"]);
        for now in [&["Resume", "Cancel"][..], &["Pause"], &["Pause", "Cancel", "Lap"], &[]] {
            assert!(!reads_much_the_same(&before, &with("00:02", now)) && !reads_much_the_same(&with("00:02", now), &before), "{now:?}");
        }
    }

    #[test]
    fn times_that_are_the_page_itself_are_no_clock() {
        let rows = |kind: i64, bits: u64, times: &[&str]| page(&times.iter().map(|time| (kind, bits, *time, "")).collect::<Vec<_>>());
        // another day of a page to book on: its hours are what is pressed
        assert!(!reads_much_the_same(&rows(9, traits::BUTTON, &["18:00", "18:30"]), &rows(9, traits::BUTTON, &["19:00", "19:30"])));
        // a list of hours that slides by half a row
        let hours = rows(48, 0, &["09:00", "10:00", "11:00"]);
        let mut slid = rows(48, 0, &["10:00", "11:00", "12:00"]);
        slid.items.iter_mut().for_each(|item| item.frame.y += 30.0);
        assert!(!reads_much_the_same(&hours, &slid));
        // an alarm that he moves from one time to another is at rest at once: whoever waits gets the newer reading, and `reads_the_same` tells them apart
        let alarm = |time: &str| page(&[(48, traits::HEADER, "Alarm", ""), (9, traits::BUTTON, time, ""), (9, traits::BUTTON, "Kaydet", "")]);
        assert!(reads_much_the_same(&alarm("Saat 07:30"), &alarm("Saat 08:00")) && !reads_the_same(&alarm("Saat 07:30"), &alarm("Saat 08:00")));
    }

    #[test]
    fn a_name_that_was_misread_leads_to_what_is_nearest() {
        let answers = page(&[(9, 0, "A Soğuk suyla yıkanır", ""), (9, 0, "C Temiz bir bezle kapatılır ve yaralı kımıldatılmaz", ""), (48, 0, "D Temiz bir bezle kapatılır ve yaralı yatırılır, denir mi", ""), (9, 0, "Bitir", "")]);
        let near = |name: &str| nearest(name, answers.items.iter()).map(|item| item.label.as_str());
        assert_eq!(near("D Temiz bir bezle kapatılır ve yaralı oturtulur"), Some("C Temiz bir bezle kapatılır ve yaralı kımıldatılmaz"));
        // half of the words, or one alone, is something else
        for other in ["Siparişi bitir", "Yaralı taşınır", "Sil", ""] {
            assert_eq!(near(other), None, "{other}");
        }
    }

    #[test]
    fn a_number_is_not_taken_apart() {
        let read = |text: &str| one_line(text, LONGEST_LABEL);
        assert_eq!((read("Kullanılabilir, 102, 77 GB"), read("1.024,  5 MB, dün"), read(" saat 5, 6 kişi ")), ("Kullanılabilir, 102,77 GB".into(), "1.024,5 MB, dün".into(), "saat 5, 6 kişi".into()));
        assert_eq!((read("Kapasite, 256 GB"), read("")), ("Kapasite, 256 GB".into(), String::new()));
    }

    #[test]
    fn a_long_note_is_shown_and_found_again_in_full() {
        let note = format!("deneme {}en yüksek 1", "kar ve yağmur ".repeat(20));
        let one = page(&[(52, 0, "Not", &note)]);
        assert_eq!(one.items[0].value.chars().count(), 80);
        assert!(render(&one).ends_with(&note), "{}", render(&one));
        assert!(one.items[0].text().ends_with("en yüksek 1") && one.items[0].full_value() == note);
        // of many long ones only the beginnings, and each says how much is missing
        let longer = note.repeat(2);
        let many = page(&[(48, 0, longer.as_str(), ""); 14]);
        let lines = render(&many);
        let missing = format!("\" [{} more letters]", longer.chars().count() - LONGEST_LABEL);
        assert!(lines.lines().skip(1).all(|line| line.ends_with(&missing) && line.chars().count() < 130) && lines.lines().count() == 15, "{lines}");
        // whoever reads gets every one whole, and knows which of them a look had cut
        assert!(super::lines(&many).iter().all(|line| line.contains(longer.trim_end())));
        assert_eq!((cut_lines(&many), cut_lines(&one)), (super::lines(&many), Vec::new()));
        // what is too long even to keep says so
        let endless = "a".repeat(LONGEST_TEXT + 100);
        let kept = page(&[(48, 0, endless.as_str(), "")]);
        assert!(super::lines(&kept)[0].ends_with(" [100 more letters]\""), "{}", &super::lines(&kept)[0][LONGEST_TEXT..]);
    }

    #[test]
    fn a_long_name_is_found_by_all_of_it() {
        // a statement to be matched in an exam: 101 letters, of which the list keeps 90
        let statement = "The study isolated the revised display as the cause of the apparent ten-percentage-point improvement.";
        let other = "The study isolated the revised display as the cause of the apparent ten-percentage-point decline in the end.";
        let exam = page(&[(9, 1, other, "Choose"), (9, 1, statement, "Choose"), (48, 0, "The study", "")]);
        assert!(matches!(find_to_press(statement, &exam), Found::One(item) if item.full_label() == statement));
        assert!(matches!(find_to_press(other, &exam), Found::One(item) if item.full_label() == other));
    }

    #[test]
    fn of_a_page_that_moved_only_what_came_is_told() {
        let shown = |from: usize| {
            let messages = ["Selam", "Tamam", "Yarın mı?", "Tamam", "Saat kaçta", "Yedide", "Tamam", "Görüşürüz"];
            let mut rows = vec![(48, traits::HEADER, "Ali", "")];
            rows.extend(messages[from..(from + 4).min(messages.len())].iter().map(|text| (48, 0, *text, "")));
            // the field below the messages does not move
            rows.push((49, 0, "Mesaj", ""));
            page(&rows)
        };
        assert_eq!(came(&shown(0), &shown(2)), (vec!["text \"Saat kaçta\"".to_owned(), "text \"Yedide\"".to_owned()], true));
        // the same word again is another message
        assert_eq!(came(&shown(2), &shown(4)).0, ["text \"Tamam\"", "text \"Görüşürüz\""]);
        assert_eq!(came(&shown(4), &shown(2)).0, ["text \"Yarın mı?\"", "text \"Tamam\""]);
        assert_eq!(came(&shown(3), &shown(3)).0, [""; 0]);
        // nothing of the page before is left
        assert_eq!(came(&page(&[(48, 0, "Bir", "")]), &page(&[(48, 0, "İki", ""), (48, 0, "Üç", "")])), (vec!["text \"İki\"".to_owned(), "text \"Üç\"".to_owned()], false));
    }

    /// [`came`] as it was until 2026-12-31: every line asked about every way, which is simple to believe and slow.
    fn came_one_by_one(before: &Screen, now: &Screen) -> (Vec<String>, bool) {
        let is_same = |a: &Item, b: &Item| a.role == b.role && a.label == b.label && a.value == b.value;
        let moves = |item: &Item| before.items.iter().filter(|old| is_same(old, item)).map(|old| old.frame.y - item.frame.y).collect::<Vec<_>>();
        let moving: Vec<(&Item, Vec<f64>)> = now.items.iter().map(|item| (item, moves(item))).filter(|(_, moves)| !moves.iter().any(|by| by.abs() < NEAR)).collect();
        let agree = |by: f64| moving.iter().filter(|(_, moves)| moves.iter().any(|other| (other - by).abs() < NEAR)).count();
        let moved = moving.iter().flat_map(|(_, moves)| moves).copied().max_by_key(|by| agree(*by));
        let is_new = |moves: &[f64]| moved.is_none_or(|by| !moves.iter().any(|other| (other - by).abs() < NEAR));
        let overlaps = moving.is_empty() || moved.is_some();
        (moving.iter().filter(|(item, moves)| is_new(moves) && !(item.label.is_empty() && item.value.is_empty())).map(|(item, _)| line(item, now, WHOLE)).collect(), overlaps)
    }

    /// A list of so many items, of which each is called by one of the first `names` of these, and the same list moved on.
    /// Rows hold several things side by side, and places are off by about as much as still counts as the same.
    fn moved_list(random: &mut StdRng, count: usize, names: usize) -> (Screen, Screen) {
        const NAMES: [&str; 14] = ["Sil", "Kabul et", "Paylaş", "", "Delete", "Accept", "Share", "İptal", "Uzat", "Renew", "Tamam", "Görüşürüz", "Ali", "Saat kaçta"];
        const OFF: [f64; 8] = [0.0, 0.0, 0.0, 0.1, 1.5, 2.999, 3.0, -3.001];
        let beside = random.random_range(1..=3);
        let height = [44.0, 60.0, 60.5][random.random_range(0..3)];
        // all that there is to scroll through
        let all: Vec<Item> = (0..count * 2)
            .map(|number| {
                let role = [Role::Button, Role::Button, Role::Text, Role::Switch][random.random_range(0..4)];
                let mut item = item(&element(9, 0, NAMES[random.random_range(0..names)], ["", "", "", "1", "açık"][random.random_range(0..5)], 0.0), role);
                item.frame.x = 20.0 + 100.0 * (number % beside) as f64;
                item.frame.y = 100.0 + height * (number / beside) as f64;
                item
            })
            .collect();
        let shown = |random: &mut StdRng, from: usize, by: f64| {
            let mut screen = page(&[]);
            screen.items = all.iter().skip(from).take(count).cloned().collect();
            for item in &mut screen.items {
                item.frame.y += OFF[random.random_range(0..OFF.len())] - by;
            }
            // a bar that stays where it is
            screen.items.extend(all.first().cloned());
            screen
        };
        let before = shown(random, 0, 0.0);
        let rows = [0, 1, 2, count / beside / 2, count / beside, count / beside + 3][random.random_range(0..6)];
        let by = height * rows as f64 + [0.0, 0.0, 2.0, 3.0, 17.0, -300.0][random.random_range(0..6)];
        let now = shown(random, (rows * beside).min(all.len()), by);
        (before, now)
    }

    #[test]
    fn what_came_is_the_same_as_when_every_line_was_asked_about_every_way() {
        let mut random = StdRng::seed_from_u64(2026);
        let (mut told, mut skipped) = (0, 0);
        for case in 0..1500 {
            let count = if case % 50 == 0 { 60 } else { random.random_range(0..25) };
            let names = random.random_range(1..=14);
            let (before, mut now) = moved_list(&mut random, count, names);
            if case % 40 == 1 && !now.items.is_empty() {
                let at = random.random_range(0..now.items.len());
                now.items[at].frame.y = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY][case % 3];
            }
            for (before, now) in [(&before, &now), (&now, &before)] {
                let came = came(before, now);
                assert_eq!(came, came_one_by_one(before, now), "case {case}:\n{}\n{}", render(before), render(now));
                told += usize::from(!came.0.is_empty());
                skipped += usize::from(!came.1);
            }
        }
        // or the lists would not try much
        assert!(told > 1000 && skipped > 100, "{told} {skipped}");
    }

    #[test]
    fn a_long_list_of_buttons_that_are_all_called_alike() {
        let mut random = StdRng::seed_from_u64(31);
        for (count, names) in [(180, 1), (180, 3), (500, 1)] {
            let (before, now) = moved_list(&mut random, count, names);
            assert_eq!(came(&before, &now), came_one_by_one(&before, &now), "{count} with {names}");
        }
        // no place at all that is a number: the way that was named last is taken, and it is near to none
        let (before, mut now) = moved_list(&mut random, 5, 1);
        now.items.iter_mut().for_each(|item| item.frame.y = f64::NAN);
        assert_eq!(came(&before, &now), came_one_by_one(&before, &now));
    }

    #[test]
    fn a_page_becomes_a_short_list() {
        let screen = page(&[
            (48, traits::HEADER, "Genel", ""),
            (9, traits::BUTTON, "Hakkında", ""),
            (40, traits::SWITCH, "Wi-Fi", "1"),
            (9, traits::BUTTON | traits::SELECTED, "Koyu", ""),
            (9, traits::BUTTON, "", ""),
            (43, traits::IMAGE, "", ""),
        ]);
        let expected = "app \"Ayarlar\"\n1 title \"Genel\"\n2 button \"Hakkında\"\n3 switch \"Wi-Fi\" = 1\n4 button \"Koyu\", selected\n5 button without a name (middle center)";
        assert_eq!(render(&screen), expected);
    }

    #[test]
    fn things_are_found_by_the_name_the_model_expects() {
        let screen = page(&[(48, traits::HEADER, "Genel", ""), (9, 1, "Genel", ""), (9, 1, "Klavye Kısayolları", ""), (9, 1, "Klavyeler", "3")]);
        let label = |name: &str| match find_to_press(name, &screen) {
            Found::One(item) => format!("{} {}", item.role.name(), item.label),
            other => format!("{other:?}").chars().take(7).collect(),
        };
        assert_eq!(label("GENEL"), "button Genel");
        assert_eq!(label("klavyeler"), "button Klavyeler");
        assert_eq!(label("Klavye"), "button Klavye Kısayolları");
        assert_eq!(label("Bluetooth"), "None");
    }

    #[test]
    fn a_heading_of_the_whole_name_is_meant_and_not_a_box_that_has_a_part_of_it() {
        // a shop on the browser phone, 2026-12-30: the lamp's name leads to the lamp, and above it one can choose the brand
        let shop = page(&[(40, 0, "Hartquill", "0"), (48, traits::HEADER, "Hartquill Daylight work lamp", "3"), (9, 1, "", "")]);
        assert!(matches!(find_to_press("Hartquill Daylight work lamp", &shop), Found::One(item) if item.role == Role::Title));
        assert!(matches!(find_to_press("Hartquill", &shop), Found::One(item) if item.role == Role::Switch));
        // whoever says more than stands there still finds it
        assert!(matches!(find_to_press("Hartquill marka kutusu", &shop), Found::One(item) if item.role == Role::Switch));
    }

    #[test]
    fn what_every_app_has_is_found_under_any_name() {
        let label = |name: &str, screen: &Screen| match find_to_press(name, screen) {
            Found::One(item) => item.label.clone(),
            _ => String::new(),
        };
        let today = page(&[(9, 1, "Close", ""), (80, traits::TAB, "Bugün", ""), (80, traits::TAB, "Arayın", ""), (48, traits::TEXT, "Ara verin", "")]);
        assert_eq!(label("Ara", &today), "Arayın");
        assert_eq!(label("Kapat", &today), "Close");
        assert_eq!(label("Mikrofonu Kapat", &today), "");
        let map = page(&[(45, traits::SEARCH_FIELD, "Apple Haritalar", ""), (9, 1, "Rehberler", "")]);
        assert_eq!(label("Haritalarda Ara", &map), "Apple Haritalar");
        assert_eq!(label("Rehber", &map), "Rehberler");
        let chat = page(&[(9, 1, "Görüntülü ara", ""), (9, 1, "Ürün ara", "")]);
        assert_eq!((label("Ara", &chat), label("Görüntülü ara", &chat)), ("Ürün ara".into(), "Görüntülü ara".into()));
    }

    #[test]
    fn something_like_the_name_is_not_the_name() {
        let screen = page(&[(9, 1, "Sil: Helsinki, Bugün", ""), (9, 1, "çöp sepeti", "")]);
        assert!(matches!(find_to_press("Sil", &screen), Found::One(item) if !is_named(item, "Sil")));
        assert!(matches!(find_to_press("Çöp Sepeti", &screen), Found::One(item) if is_named(item, "Çöp Sepeti")));
    }

    #[test]
    fn a_name_that_every_row_has_does_not_tell_which_is_meant() {
        let books = page(&[(48, 0, "Ay", ""), (9, 1, "Uzat", ""), (48, 0, "Kum", ""), (9, 1, "Uzat", ""), (9, 1, "Geri", "")]);
        assert!(matches!(find_to_press("Uzat", &books), Found::Several(items) if items.len() == 2));
        assert!(matches!(find_to_press("Geri", &books), Found::One(_)));
        // the same thing twice, in the bar above and on the page
        let mut twice = page(&[(9, 1, "Ekle", ""), (9, 1, "Ekle", "")]);
        twice.items[0].frame.width = 60.0;
        assert!(matches!(find_to_press("Ekle", &twice), Found::One(item) if item.frame.width == 60.0));
    }

    #[test]
    fn the_words_of_a_name_may_stand_in_another_order() {
        let chats = page(&[(9, 1, "Apartman, Hasan: Kapıcı geldi", ""), (9, 1, "Hasan Kapıcı, Tamam abi", ""), (9, 1, "Hasan", "")]);
        assert!(find_in_other_order("Kapıcı Hasan", &chats).is_some_and(|item| item.label.starts_with("Hasan Kapıcı")));
        assert_eq!(find_in_other_order("Kapıcı Osman", &chats), None);
        let two = page(&[(9, 1, "Mehmet Ali, Selam", ""), (9, 1, "Mehmet Ali, Tamam", "")]);
        assert_eq!(find_in_other_order("Ali Mehmet", &two), None);
    }

    /// As Safari tells `<li role="option">` (iPhone simulator with iOS 27.2, 2026-12-31).
    #[test]
    fn a_choice_that_is_told_twice_is_read_once() {
        let web = |label: &str, traits: u64| Element { label: label.into(), traits: traits::WEB | traits, frame: Rect { x: 8.0, y: 90.0, width: 300.0, height: 30.0 }, ..ax::blank(ObjectRef { pid: 7, id: 2, is_app: false }) };
        let name = |element: Element| item(&element, role(&element).expect("a role")).label;
        for (told, read) in [("Kırmızı, Kırmızı", "Kırmızı"), ("New York, NY, New York, NY", "New York, NY"), ("Kırmızı, mavi", "Kırmızı, mavi"), ("çç", "çç")] {
            assert_eq!(name(web(told, 0)), read);
        }
        assert_eq!([", ", ",", ""].map(said_once), [", ", ",", ""]);
        assert_eq!(name(web("Bir, Bir", traits::TEXT)), "Bir, Bir");
    }

    #[test]
    fn the_mark_before_a_line_of_a_list_is_no_button() {
        const WEB: u64 = traits::WEB | traits::SCROLLABLE | traits::TEXT_OPERATIONS;
        let list = page(&[(0, WEB, "•", ""), (48, WEB | traits::TEXT, "bread", ""), (0, WEB, "2", ""), (9, WEB | traits::BUTTON, "B 56", ""), (0, WEB, "12.", ""), (0, WEB, "Sil", ""), (0, WEB | traits::POPUP, "Size", "Large")]);
        let told: Vec<(Role, &str)> = list.items.iter().map(|item| (item.role, item.label.as_str())).collect();
        assert_eq!(told, [(Role::Text, "bread"), (Role::Text, "2"), (Role::Button, "B 56"), (Role::Text, "12."), (Role::Button, "Sil"), (Role::Button, "Size")]);
    }

    #[test]
    fn a_browser_says_that_its_page_is_still_on_its_way() {
        let safari = |rows: &[(i64, u64, &str, &str)]| Screen { bundle_id: "com.apple.mobilesafari".into(), ..page(rows) };
        let (address, cross, arrow) = ((9, 1, "Adres", "ornek.fi"), (9, 1, "Kapat", ""), (9, 1, "yenile", ""));
        assert!(is_without_its_page(&safari(&[address, cross])));
        // a document that is no page of the web has come, and so has a page whose pictures are still missing
        assert!(!is_without_its_page(&safari(&[address, arrow])) && !is_without_its_page(&safari(&[(48, traits::TEXT | traits::WEB, "Koşullar", ""), address, cross])));
        // of the next one there is only its name at first, and as long as that is so it is no thing of the page
        let name = Element { label: "Koşullar".into(), traits: traits::WEB | traits::SCROLLABLE, frame: Rect { x: 0.0, y: 62.0, width: 165.0, height: 293.0 }, ..crate::ax::blank(ObjectRef { pid: 2, id: 90, is_app: false }) };
        let stop = |identifier: &str| Element { label: "Kapat".into(), kind: 9, identifier: identifier.into(), frame: Rect { x: 281.0, y: 806.0, width: 18.0, height: 20.0 }, ..crate::ax::blank(ObjectRef { pid: 1, id: 91, is_app: false }) };
        let root = Element { frame: Rect { x: 0.0, y: 0.0, width: 402.0, height: 874.0 }, ..crate::ax::blank(ObjectRef { pid: 1, id: 1, is_app: true }) };
        let read = |rest: &[Element]| Screen { bundle_id: "com.apple.mobilesafari".into(), ..encode("Safari", &[[root.clone()].as_slice(), rest].concat()) };
        assert!(is_without_its_page(&read(&[name.clone(), stop("StopButton")])) && !is_without_its_page(&read(&[name.clone(), stop("ReloadButton")])));
        assert!(!is_without_its_page(&read(&[name.clone(), Element { object: ObjectRef { pid: 2, id: 92, is_app: false }, ..name }, stop("StopButton")])));
        // its bookmarks have a cross of their own, and other apps ask for addresses
        assert!(!is_without_its_page(&safari(&[(9, 1, "Yer İmleri", ""), cross])) && !is_without_its_page(&page(&[address, cross])));
    }

    #[test]
    fn a_page_says_itself_that_it_is_loading() {
        assert!(page(&[(48, 0, "Yükleniyor…", "")]).is_loading && !page(&[(48, 0, "Fotoğraflar yükleniyor, 3 kaldı", "")]).is_loading);
    }

    #[test]
    fn turkish_endings_do_not_matter() {
        let screen = page(&[(48, traits::TEXT, "Arkaya Dokunma ile iPhone'un arkasına dokunun", ""), (9, 1, "Arkaya Dokun", ""), (9, 1, "Dokunma Uyarlamaları", "")]);
        assert!(matches!(find_to_press("Arkaya Dokunma", &screen), Found::One(item) if item.label == "Arkaya Dokun"));
        assert!(matches!(find_to_read("Arkaya Dokunma", &screen), Found::One(item) if item.role == Role::Text));
        assert_eq!(find_to_press("Bluetooth", &screen), Found::None);
        let shop = page(&[(9, 1, "Sepete Ekle", ""), (9, 1, "Favorilere ekle", ""), (9, 1, "Siparişlerim, 2 yeni", ""), (9, 1, "Bildirimler (4)", "")]);
        assert_eq!([find_to_press("Sepetim", &shop), find_to_press("Favorilerim", &shop)], [Found::None, Found::None]);
        assert!(matches!(find_to_press("Siparişler", &shop), Found::One(item) if item.label.starts_with("Siparişlerim")));
        assert!(matches!(find_to_press("Bildirimlerim", &shop), Found::One(item) if item.label.starts_with("Bildirimler")));
        let settings = page(&[(9, 1, "Depolama ve veriler", ""), (9, 1, "Verici", "")]);
        assert!(matches!(find_to_press("Depolama ve veri", &settings), Found::One(item) if item.label == "Depolama ve veriler"));
        assert_eq!(find_to_press("Depo", &page(&[(9, 1, "Leylak", "")])), Found::None);
    }

    #[test]
    fn a_wheel_has_arrived_only_at_the_whole_value() {
        for (now, wanted) in [("7 saat", "7"), ("07", "7"), ("25 Aralık Cuma", "25 Ara"), ("15:30", "15:30"), ("1", "1")] {
            assert!(has_reached(now, wanted), "{now} for {wanted}");
        }
        for (now, wanted) in [("25 Oca", "25 Ara"), ("15:45", "15:30"), ("17", "7"), ("0", "1"), ("7", "")] {
            assert!(!has_reached(now, wanted), "{now} for {wanted}");
        }
    }

    #[test]
    fn an_empty_search_field_is_named_after_its_hint() {
        let screen = page(&[(45, traits::SEARCH_FIELD, "", "Arayın")]);
        assert_eq!(render(&screen), "app \"Ayarlar\"\n1 search \"Arayın\"");
    }
}
