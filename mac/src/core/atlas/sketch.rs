//! What a page has of the app's own, and what somebody did on it.

use std::collections::{BTreeMap, BTreeSet};

use super::super::screen::{HOME_SCREEN, Item, Role, Screen};
use super::super::words::fold;
use super::super::{guard, usage};
use super::names::{Said, is_judged, is_of_interfaces, own_name, plain_name};
use super::{Edge, Kind, Sign, State};

/// Apps that show pages of others, which look like the app's own. Only what is known to be the browser's counts.
const OF_BROWSERS: [&str; 16] = [
    " sekmeler ", " yeni sekme ", " tum sekmeler ", " yer imleri ", " paylas ", " daha fazla ", " menu ", " sayfa menusu ", " tabs ", " new tab ", " all tabs ", " bookmarks ", " share ", " more ", " valilehdet ", " jaa ",
];

/// Apps in which the tabs below are sheets of the owner's, which he has named himself.
const OF_DOCUMENTS: [&str; 9] = [
    "com.apple.Numbers", "com.apple.Pages", "com.apple.Keynote", "com.microsoft.Office.Excel", "com.microsoft.Office.Word", "com.microsoft.Office.Powerpoint", "com.google.Sheets", "com.google.Docs", "com.google.Slides",
];

/// With which a page is left that lies over another one.
const EXITS: [&str; 15] = [" geri ", " back ", " takaisin ", " kapat ", " close ", " sulje ", " vazgec ", " iptal ", " cancel ", " peruuta ", " bitti ", " tamam ", " done ", " ok ", " valmis "];
const BACKS: [&str; 3] = [" geri ", " back ", " takaisin "];

/// A name as it stands on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Named {
    pub(super) name: String,
    /// He has used it himself, so it may only be told if the map had it before.
    pub(super) is_his: bool,
}

impl Named {
    fn new(name: String, said: &Said) -> Self {
        Self { is_his: said.has(&name), name }
    }

    /// Whether it may be believed at first sight.
    pub(super) fn is_plain(&self) -> bool {
        !self.is_his && is_of_interfaces(&self.name)
    }
}

/// Where a control stands, and whether its name is one he has used himself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stand {
    pub(super) edge: Edge,
    pub(super) is_his: bool,
}

/// Buttons side by side at the bottom, one of which is selected. They may be tabs that do not say so, or a switch among others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) names: Vec<Named>,
    pub(super) selected: String,
}

/// A page without anything that is the owner's, but for the names that are marked as his. It is never written down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sketch {
    pub(super) app: String,
    /// Those at the bottom of a page that lies over no other one. On others they may be anything.
    pub(super) tabs: Vec<Named>,
    /// The one that is selected.
    pub(super) tab: Option<Named>,
    pub(super) choice: Option<Choice>,
    pub(super) heading: Option<Named>,
    /// It can be left for the page it came from.
    pub(super) has_exit: bool,
    pub(super) controls: BTreeMap<Sign, Stand>,
    /// The bars on which any button can be seen, whatever its name.
    pub(super) bars: BTreeSet<Edge>,
    pub(super) state: State,
    /// It has come to rest, so that what is not on it is missing, or further down.
    pub(super) is_whole: bool,
}

impl Sketch {
    /// For a page that nobody has waited for: more of it may still be coming.
    pub fn in_part(self) -> Self {
        Self { is_whole: false, ..self }
    }

    /// The page as it is if the buttons at the bottom are tabs.
    pub(super) fn with_choice_as_tabs(&self) -> Self {
        let Some(choice) = &self.choice else { return self.clone() };
        let is_one = |sign: &Sign| sign.kind == Kind::Button && choice.names.iter().any(|named| named.name == sign.name);
        Self {
            tabs: choice.names.clone(),
            tab: choice.names.iter().find(|named| named.name == choice.selected).cloned(),
            controls: self.controls.iter().filter(|(sign, stand)| stand.edge != Edge::Below || !is_one(sign)).map(|(sign, stand)| (sign.clone(), *stand)).collect(),
            ..self.clone()
        }
    }
}

fn edge(item: &Item, screen: &Screen) -> Edge {
    match () {
        () if item.frame.y + item.frame.height <= screen.frame.y + screen.frame.height * 0.14 => Edge::Above,
        () if item.frame.y >= screen.frame.y + screen.frame.height * 0.78 => Edge::Below,
        () => Edge::Page,
    }
}

fn is_narrow(item: &Item, screen: &Screen) -> bool {
    item.frame.width < screen.frame.width * 0.45
}

fn is_back(item: &Item, screen: &Screen) -> bool {
    screen.back == Some(item.object) || BACKS.contains(&fold(&item.label).as_str())
}

fn has_exit(screen: &Screen) -> bool {
    screen.back.is_some() || screen.items.iter().any(|item| !item.is_web && item.role == Role::Button && edge(item, screen) == Edge::Above && EXITS.contains(&fold(&item.label).as_str()))
}

fn is_tab(item: &Item, screen: &Screen) -> bool {
    item.role == Role::Tab && !item.is_web && edge(item, screen) == Edge::Below
}

/// Whether the tabs of this app are its own.
fn has_own_tabs(screen: &Screen) -> bool {
    !guard::is_browser(&screen.bundle_id) && !OF_DOCUMENTS.contains(&screen.bundle_id.as_str())
}

/// Three or more buttons side by side at the bottom, exactly one of which is selected.
fn choice(screen: &Screen, said: &Said) -> Option<Choice> {
    const SAME_LINE: f64 = 8.0;
    let is_button = |item: &&Item| item.role == Role::Button && !item.is_web && is_narrow(item, screen) && edge(item, screen) == Edge::Below;
    let selected = screen.items.iter().filter(is_button).find(|item| item.is_selected)?;
    let line: Vec<&Item> = screen.items.iter().filter(is_button).filter(|item| (item.frame.center().1 - selected.frame.center().1).abs() < SAME_LINE).collect();
    let is_choice = line.len() >= 3 && line.iter().filter(|item| item.is_selected).count() == 1;
    let names = line.iter().filter_map(|item| own_name(&item.label)).map(|name| Named::new(name, said)).collect();
    own_name(&selected.label).filter(|_| is_choice).map(|selected| Choice { names, selected })
}

/// What a control that is no tab at the bottom is known by, if its name is one that apps use.
fn sign(item: &Item, screen: &Screen, said: &Said) -> Option<(Sign, Stand)> {
    let (is_browser, edge) = (guard::is_browser(&screen.bundle_id), edge(item, screen));
    let named = |kind: Kind, name: String| (Sign { kind, name: name.clone() }, Stand { edge, is_his: said.has(&name) });
    let own = |kind: Kind| own_name(&item.label).map(|name| named(kind, name));
    let nameless = |kind: Kind, name: &str| (Sign { kind, name: name.into() }, Stand { edge, is_his: false });
    let is_only_field = || screen.items.iter().filter(|item| item.role.takes_text()).count() == 1;
    let is_button = edge != Edge::Page && is_narrow(item, screen);
    match item.role {
        _ if item.is_web => None,
        Role::Button if is_browser => plain_name(&item.label).filter(|name| is_button && OF_BROWSERS.contains(&fold(name).as_str())).map(|name| named(Kind::Button, name)),
        // it is found by what it is for, and what it shows may be what was searched for last
        Role::Search => Some(own(Kind::Search).filter(|(_, stand)| !is_browser && !stand.is_his).unwrap_or_else(|| nameless(Kind::Search, "Ara"))),
        _ if is_browser => None,
        // a field without a name shows what is in it as one
        Role::Field => own(Kind::Field).filter(|(_, stand)| !stand.is_his || !is_only_field()).or_else(|| is_only_field().then(|| nameless(Kind::Field, ""))),
        Role::Switch => own(Kind::Switch),
        Role::Tab => own(Kind::Tab),
        Role::Button if is_button && !is_back(item, screen) => own(Kind::Button).filter(|(sign, _)| is_judged(&sign.name)),
        _ => None,
    }
}

/// Whether anything of this page may be learned at all.
fn is_open(screen: &Screen) -> bool {
    let is_ours = [HOME_SCREEN, guard::OWN, guard::VAULT, ""].contains(&screen.bundle_id.as_str());
    !is_ours && !screen.has_secret && !guard::is_closed(screen) && !usage::is_private(&screen.bundle_id, &screen.app)
}

/// What a page has of the app's own. `None` if nothing of it may be learned.
pub fn sketch(screen: &Screen, said: &Said) -> Option<Sketch> {
    if !is_open(screen) || screen.items.is_empty() {
        return None;
    }
    let has_exit = has_exit(screen);
    let has_tabs = has_own_tabs(screen) && !has_exit;
    let tabs = || screen.items.iter().filter(|item| has_tabs && is_tab(item, screen));
    let named = |item: &Item| plain_name(&item.label).map(|name| Named::new(name, said));
    // over a web page may stand how that is called
    let has_heading = !guard::is_browser(&screen.bundle_id) && !screen.items.iter().any(|item| item.is_web);
    let is_heading = |item: &&Item| item.role == Role::Title && item.frame.center().1 < screen.frame.y + screen.frame.height / 4.0;
    // the first one may be a person, and then what stands under it is no better
    let heading = screen.items.iter().find(is_heading).filter(|_| has_heading);
    let is_name_of_app = |item: &Item| fold(&item.label) == fold(&screen.app);
    let is_on_bar = |item: &&Item| item.role == Role::Button && !item.is_web && is_narrow(item, screen) && !is_back(item, screen);
    Some(Sketch {
        app: screen.bundle_id.clone(),
        tabs: tabs().filter_map(named).collect(),
        tab: tabs().find(|item| item.is_selected).and_then(named),
        choice: choice(screen, said).filter(|_| has_tabs && tabs().next().is_none()),
        heading: heading.and_then(|item| match own_name(&item.label) {
            Some(name) => Some(Named::new(name, said)),
            None => plain_name(&item.label).filter(|_| is_name_of_app(item)).map(|name| Named { name, is_his: false }),
        }),
        has_exit,
        controls: screen.items.iter().filter(|item| item.is_enabled && !is_tab(item, screen)).filter_map(|item| sign(item, screen, said)).collect(),
        bars: screen.items.iter().filter(is_on_bar).map(|item| edge(item, screen)).filter(|edge| *edge != Edge::Page).collect(),
        state: State { is_written: screen.items.iter().any(|item| item.role == Role::Field && !item.value.is_empty()), has_keyboard: screen.return_key.is_some() },
        is_whole: !screen.is_loading,
    })
}

/// The same of a page that comes while the one before, `from`, may still be there: what was on that one may belong to it.
pub fn sketch_arriving(screen: &Screen, from: &Screen, said: &Said) -> Option<Sketch> {
    let is_new = |item: &&Item| is_tab(item, screen) || !from.items.iter().any(|old| old.object == item.object);
    let items: Vec<Item> = screen.items.iter().filter(is_new).cloned().collect();
    let is_alone = items.len() == screen.items.len();
    let arriving = Screen { items, back: screen.back.filter(|back| from.back != Some(*back)), ..screen.clone() };
    sketch(&arriving, said).map(|sketch| Sketch { is_whole: sketch.is_whole && is_alone, ..sketch })
}

/// What was pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pressed {
    Own(Sign),
    /// The same with a name he has used himself. It counts only if the map had it before.
    His(Sign),
    /// Something the page lists.
    Row,
    /// It has a name that may be somebody's, or none.
    Unknown,
}

pub fn pressed(item: &Item, screen: &Screen, said: &Said) -> Pressed {
    if is_tab(item, screen) {
        let tab = plain_name(&item.label).map(|name| Named::new(name, said)).filter(|named| named.is_plain() && has_own_tabs(screen) && !has_exit(screen));
        // where another one leads is told by the tab that is selected then
        return tab.map_or(Pressed::Unknown, |named| Pressed::Own(Sign { kind: Kind::Tab, name: named.name }));
    }
    match sign(item, screen, said) {
        Some((sign, stand)) => if stand.is_his { Pressed::His(sign) } else { Pressed::Own(sign) },
        None if edge(item, screen) == Edge::Page && !item.is_web && !guard::is_browser(&screen.bundle_id) => Pressed::Row,
        None => Pressed::Unknown,
    }
}

/// What happened on the way, as far as a map is made of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// An app was opened, wherever it was left.
    Opened,
    /// The app's search has found something.
    Found,
    Saw(Sketch),
    Pressed(Pressed),
    /// Something was written into it.
    Wrote(Pressed),
    /// The page was moved, so some of it cannot be seen.
    Scrolled,
    /// It is at its top again.
    Top,
    /// Something of this name was looked for on all of the page, and it was not there.
    Missed(String),
    /// Whatever comes now, nobody knows what led there.
    Turned,
}
