//! Maps of the apps: which pages an app has, which controls of its own stand on them, and where those lead. Made from what is
//! seen on the way anyway, and told to the model with a task, so that it writes the whole way at once.
//!
//! What the owner has in an app never gets in: no people, messages, titles, files or amounts. A control counts only by its role,
//! its place and its name, and a name is only believed if all of its words are words of interfaces. A page is never called by its
//! heading if it may be about something of his, as whatever opens from a list is.

mod names;
mod sketch;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use names::{Said, is_seeking};
pub use sketch::{Pressed, Sketch, Step, pressed, sketch, sketch_arriving};

use self::names::is_of_interfaces;
use self::sketch::{Named, Stand};
use super::prompt::disarm;
use super::words::fold;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Atlas {
    pub maps: Vec<Map>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Map {
    /// The app's bundle id.
    pub app: String,
    tabs: Vec<Tab>,
    /// The bar whose names nobody can vouch for yet.
    bar: Option<Bar>,
    pub places: Vec<Place>,
    pub last: Date,
}

/// One of those at the bottom, which are the same on every page that has them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Tab {
    name: String,
    /// It says itself that it is a tab, and is no button that acts as one.
    is_declared: bool,
    missed: u32,
}

/// Tabs with a word that no interface is known to use: they may be the app's, as "Vitrin", or sheets that he has named. They are
/// the app's if the same ones are there again on another day and on another page. Until then only a print of them is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Bar {
    print: String,
    visits: u32,
    /// Prints of those that were selected.
    pages: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    called: Called,
    controls: Vec<Control>,
    /// How many requests came by.
    visits: u32,
}

/// What a page is known by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Called {
    /// What an app without tabs opens with.
    First,
    /// Its tab or its heading.
    Page(String),
    /// Nothing says how it is called, only which button led there and from where. Two pages may have one of the same name.
    Behind { from: Box<Called>, button: String },
    /// What the app's own search shows.
    Found,
    /// What opens when a row of that page is pressed. Which row that was is nobody's business.
    Row(Box<Called>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Tab,
    Search,
    Field,
    Switch,
    Button,
    /// Any of the things that a page lists. It has no name here.
    Row,
}

/// A control as it is told apart from the others of its page.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Sign {
    kind: Kind,
    /// Empty for a row, and for the only field of a page if its name may be something else.
    name: String,
}

/// Where on a page something stands. The bars stay where they are when the page is scrolled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Edge {
    Above,
    Below,
    Page,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Control {
    sign: Sign,
    edge: Edge,
    /// It was seen without scrolling, so that it is missing if it is not there then.
    is_up: bool,
    /// How many requests saw it.
    visits: u32,
    /// It was used on a way that ended well.
    is_proven: bool,
    /// How often in a row it was not where it had been.
    missed: u32,
    /// How the page was when it was seen. Many a button comes only with the text.
    seen: BTreeSet<State>,
    leads_to: Option<Called>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
struct State {
    /// Something stands in a field.
    is_written: bool,
    /// The keyboard covers what is below.
    has_keyboard: bool,
}

pub(super) const MOST_MAPS: usize = 40;
const MOST_TABS: usize = 8;
const MOST_PLACES: usize = 14;
const MOST_CONTROLS: usize = 12;
/// A control is told after so many requests saw it, unless it is a tab or has proved itself.
const ENOUGH_VISITS: u32 = 2;
/// Nobody counts further, so that the map of an app that is known by heart stays as it is.
const MOST_VISITS: u32 = 20;
/// A control that was not where it had been so often is gone.
const MOST_MISSES: u32 = 2;
/// So many buttons one after another may lead to a page without a name.
const DEEPEST: usize = 3;
/// About so many letters of a map are told.
const LONGEST_TOLD: usize = 700;

impl Called {
    /// How it is called when it is told of.
    fn name(&self) -> String {
        match self {
            Self::First => "the first page".into(),
            Self::Page(name) => name.clone(),
            Self::Behind { from, button } => format!("the page \"{button}\" on {} opens", from.name()),
            Self::Found => "what find shows".into(),
            Self::Row(of) => format!("the page of a row on {}", of.name()),
        }
    }

    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Page(a), Self::Page(b)) => fold(a) == fold(b),
            (Self::Row(a), Self::Row(b)) => a.is(b),
            (Self::Behind { from: a, button: one }, Self::Behind { from: b, button: other }) => fold(one) == fold(other) && a.is(b),
            _ => self == other,
        }
    }

    /// What is behind something of his may be called like it.
    fn is_about_his(&self) -> bool {
        match self {
            Self::First | Self::Page(_) => false,
            Self::Found | Self::Row(_) => true,
            Self::Behind { from, .. } => from.is_about_his(),
        }
    }

    fn depth(&self) -> usize {
        match self {
            Self::First | Self::Page(_) | Self::Found => 0,
            Self::Row(from) | Self::Behind { from, .. } => from.depth() + 1,
        }
    }

    /// The names it is made of.
    fn names(&self) -> Vec<&str> {
        match self {
            Self::First | Self::Found => Vec::new(),
            Self::Page(name) => vec![name],
            Self::Behind { from, button } => [from.names(), vec![button.as_str()]].concat(),
            Self::Row(of) => of.names(),
        }
    }
}

impl Map {
    /// Every name in it that may turn out to be his.
    fn names<'a>(&'a self) -> impl Iterator<Item = &'a str> {
        let of_control = |control: &'a Control| std::iter::once(control.sign.name.as_str()).chain(control.leads_to.iter().flat_map(Called::names));
        let of_place = move |place: &'a Place| place.called.names().into_iter().chain(place.controls.iter().flat_map(of_control));
        self.tabs.iter().map(|tab| tab.name.as_str()).chain(self.places.iter().flat_map(of_place))
    }

    fn new(app: &str, today: Date) -> Self {
        Self { app: app.to_owned(), tabs: Vec::new(), bar: None, places: Vec::new(), last: today }
    }

    fn place(&self, called: &Called) -> Option<&Place> {
        self.places.iter().find(|place| place.called.is(called))
    }

    fn has_tab(&self, name: &str) -> bool {
        self.tabs.iter().any(|tab| fold(&tab.name) == fold(name))
    }

    fn has_sign(&self, sign: &Sign) -> bool {
        self.places.iter().flat_map(|place| &place.controls).any(|control| control.sign == *sign)
    }
}

impl Place {
    fn signs(&self) -> BTreeSet<&Sign> {
        self.controls.iter().map(|control| &control.sign).filter(|sign| sign.kind != Kind::Row).collect()
    }
}

// Learning

/// All that one request saw of a page.
struct Visit<'a> {
    called: Called,
    /// It is surely that page. Of any other nothing is learned, but what is missing on it counts.
    is_certain: bool,
    /// And whether it was at its top then.
    seen: Vec<(&'a Sketch, bool)>,
    is_at_top: bool,
    used: Vec<&'a Sign>,
    /// Where what was pressed led.
    led: Vec<(Sign, Called)>,
    /// What was looked for in vain.
    missed: Vec<String>,
    /// How the page was called before its heading had come.
    replaces: Option<Called>,
}

/// What led to the page that is seen next.
enum Came<'a> {
    Opened,
    Found,
    /// It is still the same.
    Stayed(Called),
    Pressed(Called, &'a Pressed),
    Unknown,
}

/// Which page somebody has come to.
struct Arrival {
    called: Called,
    is_certain: bool,
    /// It was taken for this one until its heading came.
    replaces: Option<Called>,
}

fn surely(called: Called) -> Option<Arrival> {
    Some(Arrival { called, is_certain: true, replaces: None })
}

fn signs(sketch: &Sketch) -> BTreeSet<&Sign> {
    sketch.controls.keys().collect()
}

/// Whether two pages have most of their controls in common. One or none says nothing.
fn is_alike(a: &BTreeSet<&Sign>, b: &BTreeSet<&Sign>) -> bool {
    let shared = a.intersection(b).count();
    shared >= 2 && shared * 10 >= a.len().max(b.len()) * 7
}

/// Whether they can be the same page: something is on both, or nothing is known of one of them.
fn may_be_same(a: &BTreeSet<&Sign>, b: &BTreeSet<&Sign>) -> bool {
    a.is_empty() || b.is_empty() || a.intersection(b).next().is_some()
}

/// What tells which page it is that somebody sees.
struct Finder<'a, 'b> {
    sketch: &'a Sketch,
    visits: &'b [Visit<'a>],
    map: Option<&'b Map>,
}

impl Finder<'_, '_> {
    fn has_visited(&self, called: &Called) -> Option<&Visit<'_>> {
        self.visits.iter().find(|visit| visit.is_certain && visit.called.is(called))
    }

    fn known(&self, called: &Called) -> Option<&Place> {
        self.map.and_then(|map| map.place(called))
    }

    /// The tab that is selected, if it is the app's own.
    fn tab(&self) -> Option<Called> {
        self.sketch.tab.as_ref().filter(|tab| tab.is_plain() || self.map.is_some_and(|map| map.has_tab(&tab.name))).map(|tab| Called::Page(tab.name.clone()))
    }

    /// The page of this heading, if somebody was on it before for sure.
    fn known_heading(&self) -> Option<Called> {
        let page = Called::Page(self.sketch.heading.as_ref()?.name.clone());
        (self.has_visited(&page).is_some() || self.known(&page).is_some()).then_some(page)
    }

    fn own_heading(&self) -> Option<Called> {
        self.sketch.heading.as_ref().filter(|heading| !heading.is_his).map(|heading| Called::Page(heading.name.clone())).or_else(|| self.known_heading())
    }

    fn looks_like(&self, called: &Called) -> bool {
        self.visits.iter().filter(|visit| visit.called.is(called)).any(|visit| visit.seen.iter().any(|(seen, _)| is_alike(&signs(seen), &signs(self.sketch))))
    }

    /// Whether what is known of a page speaks against it.
    fn fits(&self, called: &Called) -> bool {
        let here = signs(self.sketch);
        self.known(called).is_none_or(|place| may_be_same(&place.signs(), &here)) && self.visits.iter().filter(|visit| visit.called.is(called)).flat_map(|visit| &visit.seen).all(|(seen, _)| may_be_same(&signs(seen), &here))
    }

    /// A page of this kind that has what this one has.
    fn twin(&self, is_of_kind: impl Fn(&Called) -> bool) -> Option<Called> {
        let here = signs(self.sketch);
        self.map?.places.iter().find(|place| is_of_kind(&place.called) && is_alike(&place.signs(), &here)).map(|place| place.called.clone())
    }

    fn first(&self) -> Option<Arrival> {
        let is_first = !self.sketch.has_exit && self.sketch.tabs.is_empty();
        is_first.then(|| Arrival { is_certain: self.fits(&Called::First), called: Called::First, replaces: None })
    }

    /// The page where he was before, if this is it again.
    fn again(&self) -> Option<Called> {
        let is_first = || (!self.sketch.has_exit && self.sketch.tabs.is_empty()).then_some(Called::First).filter(|first| (self.has_visited(first).is_some() || self.known(first).is_some()) && !signs(self.sketch).is_empty() && self.fits(first));
        self.known_heading().or_else(is_first).or_else(|| self.visits.iter().filter(|visit| visit.is_certain).map(|visit| &visit.called).find(|called| self.looks_like(called)).cloned())
    }

    /// Nobody pressed anything, but the page may have changed by itself, or its heading comes only now.
    fn stayed(&self, place: &Called) -> Option<Arrival> {
        let Some(heading) = &self.sketch.heading else { return surely(place.clone()) };
        match place {
            Called::Page(name) if fold(name) == fold(&heading.name) => surely(place.clone()),
            Called::First | Called::Behind { .. } if !place.is_about_his() && self.fits(place) => match self.own_heading() {
                Some(called) => Some(Arrival { called, is_certain: true, replaces: Some(place.clone()) }),
                None => surely(place.clone()),
            },
            _ if self.looks_like(place) => surely(place.clone()),
            _ => match self.known_heading() {
                Some(page) => surely(page),
                None if self.fits(place) => surely(place.clone()),
                None => None,
            },
        }
    }

    /// Where a button of the app's own led.
    fn behind(&self, from: &Called, sign: &Sign) -> Option<Arrival> {
        if self.sketch.heading.is_none() && self.looks_like(from) {
            return surely(from.clone());
        }
        // a chat has buttons, too, and its name goes on standing above what they open
        if let Some(page) = if from.is_about_his() { self.known_heading() } else { self.own_heading() } {
            return surely(page);
        }
        let led_before = || self.known(from)?.controls.iter().find(|control| control.sign == *sign)?.leads_to.clone().filter(|to| self.fits(to));
        let is_like_it = |called: &Called| matches!(called, Called::Behind { button, .. } if fold(button) == fold(&sign.name));
        let anew = || (from.depth() < DEEPEST).then(|| Called::Behind { from: Box::new(from.clone()), button: sign.name.clone() });
        self.again().or_else(led_before).or_else(|| self.twin(is_like_it)).or_else(anew).and_then(surely)
    }

    /// Where a row led. Its heading is what stood on the row.
    fn of_row(&self, from: &Called) -> Option<Arrival> {
        if self.looks_like(from) {
            return surely(from.clone());
        }
        // a row of a row leads anywhere
        if from.is_about_his() && *from != Called::Found {
            return None;
        }
        // the same page opens for the rows of a list and for those of a search
        let called = self.twin(|called| matches!(called, Called::Row(_))).unwrap_or_else(|| Called::Row(Box::new(from.clone())));
        Some(Arrival { is_certain: self.fits(&called), called, replaces: None })
    }

    /// Which page this is. `None` if that cannot be told without saying more than allowed.
    fn arrival(&self, came: &Came<'_>) -> Option<Arrival> {
        if let Some(tab) = self.tab() {
            return surely(tab);
        }
        match came {
            Came::Stayed(place) => self.stayed(place),
            Came::Opened if self.sketch.has_exit => self.known_heading().and_then(surely),
            Came::Opened => self.own_heading().map_or_else(|| self.first(), surely),
            Came::Found => surely(Called::Found),
            Came::Pressed(from, Pressed::Own(sign)) => match sign.kind {
                Kind::Tab => surely(Called::Page(sign.name.clone())),
                Kind::Search | Kind::Button => self.behind(from, sign),
                _ => self.stayed(from),
            },
            Came::Pressed(from, Pressed::Row) => self.of_row(from),
            Came::Pressed(from, _) if self.looks_like(from) => surely(from.clone()),
            Came::Pressed(..) | Came::Unknown => self.again().and_then(surely),
        }
    }
}

/// The names of buttons at the bottom that are tabs without saying so: pressing one moved the selection to it and led to another
/// page, or the map knows them.
fn acting_tabs<'a>(atlas: &'a Atlas, way: &'a [Step]) -> BTreeMap<&'a str, Vec<&'a str>> {
    let names = |sketch: &'a Sketch| sketch.choice.iter().flat_map(|choice| &choice.names).map(|named| named.name.as_str()).collect::<Vec<_>>();
    let mut before: Option<&Sketch> = None;
    let mut button: Option<&str> = None;
    let mut acting: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for step in way {
        match step {
            Step::Saw(now) => {
                let has_moved = |old: &'a Sketch| {
                    let (Some(from), Some(to)) = (&old.choice, &now.choice) else { return false };
                    let leads_on = old.heading != now.heading || old.controls.keys().ne(now.controls.keys());
                    old.app == now.app && names(old) == names(now) && !now.choice.iter().flat_map(|choice| &choice.names).any(|named| named.is_his) && from.selected != to.selected && button == Some(&to.selected) && leads_on
                };
                if before.is_some_and(has_moved) {
                    acting.insert(&now.app, names(now));
                }
                before = Some(now);
            }
            Step::Pressed(Pressed::Own(sign)) if sign.kind == Kind::Button => button = Some(&sign.name),
            Step::Pressed(_) | Step::Opened | Step::Found | Step::Turned => button = None,
            Step::Wrote(_) | Step::Scrolled | Step::Top | Step::Missed(_) => {}
        }
    }
    // where tabs say what they are, buttons are buttons
    let undeclared = atlas.maps.iter().filter(|map| !map.tabs.is_empty() && map.tabs.iter().all(|tab| !tab.is_declared));
    undeclared.for_each(|map| drop(acting.insert(&map.app, map.tabs.iter().map(|tab| tab.name.as_str()).collect())));
    acting.retain(|app, _| !atlas.maps.iter().any(|map| map.app == *app && map.tabs.iter().any(|tab| tab.is_declared)));
    acting
}

/// The way with tabs as tabs, and with those of his names that the maps had before.
fn read(atlas: &Atlas, way: &[Step]) -> Vec<Step> {
    let acting = acting_tabs(atlas, way);
    let is_same_bar = |sketch: &Sketch| {
        let (Some(choice), Some(tabs)) = (&sketch.choice, acting.get(sketch.app.as_str())) else { return false };
        let shared = choice.names.iter().filter(|named| tabs.contains(&named.name.as_str())).count();
        shared >= 2 && shared * 3 >= tabs.len() * 2
    };
    let mut last: Option<Sketch> = None;
    way.iter().map(|step| match step {
        Step::Saw(sketch) => {
            let sketch = if is_same_bar(sketch) { sketch.with_choice_as_tabs() } else { sketch.clone() };
            last = Some(sketch.clone());
            Step::Saw(sketch)
        }
        Step::Pressed(Pressed::Own(sign)) if sign.kind == Kind::Button && last.as_ref().is_some_and(|sketch| sketch.choice.is_some() && sketch.tabs.iter().any(|tab| tab.name == sign.name)) => {
            Step::Pressed(Pressed::Own(Sign { kind: Kind::Tab, name: sign.name.clone() }))
        }
        Step::Pressed(Pressed::His(sign)) => {
            let is_known = last.as_ref().and_then(|sketch| atlas.maps.iter().find(|map| map.app == sketch.app)).is_some_and(|map| map.has_sign(sign));
            Step::Pressed(if is_known { Pressed::Own(sign.clone()) } else { Pressed::Unknown })
        }
        other => other.clone(),
    }).collect()
}

/// The pages a request came by, for each app. `way` has been read.
fn visits<'a>(atlas: &Atlas, way: &'a [Step]) -> BTreeMap<&'a str, Vec<Visit<'a>>> {
    let mut all: BTreeMap<&str, Vec<Visit>> = BTreeMap::new();
    let mut came = Came::Unknown;
    let mut app = "";
    // the page at hand, by its place in the list, and where it was moved before anybody saw it
    let mut here: Option<usize> = None;
    let mut moved: Option<bool> = None;
    for step in way {
        match step {
            Step::Saw(sketch) => {
                if sketch.app != app && matches!(came, Came::Stayed(_) | Came::Pressed(..)) {
                    came = Came::Unknown;
                }
                app = &sketch.app;
                let visits = all.entry(app).or_default();
                let map = atlas.maps.iter().find(|map| map.app == app);
                let Some(Arrival { called, is_certain, replaces }) = (Finder { sketch, visits, map }).arrival(&came) else {
                    (came, here) = (Came::Unknown, None);
                    continue;
                };
                if let Some(old) = &replaces {
                    rename(visits, old, &called);
                }
                let known = visits.iter().position(|visit| visit.is_certain == is_certain && visit.called.is(&called));
                if is_certain
                    && let Came::Pressed(from, what) = &came
                    && !from.is(&called)
                    && let Some(before) = visits.iter_mut().find(|visit| visit.is_certain && visit.called.is(from))
                {
                    match what {
                        Pressed::Own(sign) => before.led.push((sign.clone(), called.clone())),
                        Pressed::Row => before.led.push((Sign { kind: Kind::Row, name: String::new() }, called.clone())),
                        Pressed::His(_) | Pressed::Unknown => {}
                    }
                }
                let was_at_top = known.map(|at| visits[at].is_at_top);
                let is_at_top = moved.take().unwrap_or_else(|| match &came {
                    // every row opens a page of its own, but a tab and a page that is left lead back to where one was
                    Came::Pressed(_, Pressed::Row) => sketch.has_exit,
                    Came::Pressed(_, Pressed::Own(sign)) if sign.kind != Kind::Tab => was_at_top.unwrap_or(sketch.has_exit),
                    _ => was_at_top.unwrap_or(false),
                });
                let at = known.unwrap_or_else(|| {
                    visits.push(Visit { called: called.clone(), is_certain, seen: Vec::new(), is_at_top, used: Vec::new(), led: Vec::new(), missed: Vec::new(), replaces: None });
                    visits.len() - 1
                });
                visits[at].seen.push((sketch, is_at_top));
                visits[at].is_at_top = is_at_top;
                visits[at].replaces = visits[at].replaces.take().or(replaces);
                here = Some(at);
                came = if is_certain { Came::Stayed(called) } else { Came::Unknown };
            }
            Step::Pressed(what) | Step::Wrote(what) => {
                if let (Pressed::Own(sign), Some(visit)) = (what, here.and_then(|at| all.get_mut(app)?.get_mut(at)).filter(|visit| visit.is_certain)) {
                    visit.used.push(sign);
                }
                if matches!(step, Step::Pressed(_)) {
                    came = if let Came::Stayed(place) = came { Came::Pressed(place, what) } else { Came::Unknown };
                    (here, moved) = (None, None);
                }
            }
            Step::Scrolled | Step::Top => match here.and_then(|at| all.get_mut(app)?.get_mut(at)) {
                Some(visit) => visit.is_at_top = *step == Step::Top,
                None => moved = Some(*step == Step::Top),
            },
            Step::Missed(name) => if let Some(visit) = here.and_then(|at| all.get_mut(app)?.get_mut(at)) {
                visit.missed.push(fold(name));
            },
            Step::Opened | Step::Found | Step::Turned => {
                came = match step {
                    Step::Opened => Came::Opened,
                    Step::Found => Came::Found,
                    _ => Came::Unknown,
                };
                (here, moved) = (None, None);
            }
        }
    }
    all
}

/// Calls a page by its heading from the start.
fn rename(visits: &mut [Visit<'_>], old: &Called, new: &Called) {
    let is_new = visits.iter().any(|visit| visit.called.is(new));
    for visit in visits {
        if visit.called.is(old) && !is_new {
            visit.called = new.clone();
        }
        visit.led.iter_mut().filter(|(_, to)| to.is(old)).for_each(|(_, to)| *to = new.clone());
    }
}

/// The map after somebody saw which of its controls are still there. Nothing new gets in.
fn checked(map: &Map, visits: &[Visit<'_>], sketches: &[&Sketch]) -> Map {
    let bars: Vec<&&Sketch> = sketches.iter().filter(|sketch| sketch.is_whole && !sketch.tabs.is_empty()).collect();
    let tab = |tab: &Tab| match () {
        () if bars.is_empty() => tab.clone(),
        () if bars.iter().any(|sketch| sketch.tabs.iter().any(|named| fold(&named.name) == fold(&tab.name))) => Tab { missed: 0, ..tab.clone() },
        () => Tab { missed: tab.missed + 1, ..tab.clone() },
    };
    let control = |control: &Control, place: &Place| {
        let here = || visits.iter().filter(|visit| visit.called.is(&place.called));
        let is_there = here().flat_map(|visit| &visit.seen).any(|(sketch, _)| sketch.controls.contains_key(&control.sign));
        // only as it was when it was seen it can be missed, and only if it cannot be further up
        let can_be_seen = |sketch: &Sketch, is_at_top: bool| match control.edge {
            Edge::Page => is_at_top && control.is_up,
            bar => is_at_top || sketch.bars.contains(&bar),
        };
        let is_expected = || here().flat_map(|visit| &visit.seen).any(|(sketch, is_at_top)| sketch.is_whole && control.seen.contains(&sketch.state) && can_be_seen(sketch, *is_at_top));
        let was_looked_for = || here().any(|visit| visit.missed.contains(&fold(&control.sign.name)));
        match is_there {
            true => Control { missed: 0, ..control.clone() },
            false if control.sign.kind != Kind::Row && (was_looked_for() || is_expected()) => Control { missed: control.missed + 1, ..control.clone() },
            false => control.clone(),
        }
    };
    let place = |place: &Place| Place { controls: place.controls.iter().map(|old| control(old, place)).collect(), ..place.clone() };
    without_lost(Map { tabs: map.tabs.iter().map(tab).collect(), places: map.places.iter().map(place).collect(), ..map.clone() })
}

/// Lets go of what was missed too often, and of the pages to which nothing else led.
fn without_lost(map: Map) -> Map {
    let is_lost = |missed: u32| missed >= MOST_MISSES;
    let lost: Vec<Called> = map.tabs.iter().filter(|tab| is_lost(tab.missed)).map(|tab| Called::Page(tab.name.clone()))
        .chain(map.places.iter().flat_map(|place| &place.controls).filter(|control| is_lost(control.missed)).filter_map(|control| control.leads_to.clone()))
        .collect();
    let tabs: Vec<Tab> = map.tabs.into_iter().filter(|tab| !is_lost(tab.missed)).collect();
    let kept = |place: Place| Place { controls: place.controls.into_iter().filter(|control| !is_lost(control.missed)).collect(), ..place };
    let places: Vec<Place> = map.places.into_iter().map(kept).collect();
    let leads: Vec<Called> = places.iter().flat_map(|place| &place.controls).filter_map(|control| control.leads_to.clone()).chain(tabs.iter().map(|tab| Called::Page(tab.name.clone()))).collect();
    let is_out_of_reach = |place: &Place| lost.iter().any(|gone| gone.is(&place.called)) && !leads.iter().any(|other| other.is(&place.called));
    let places = places.into_iter().filter(|place| !is_out_of_reach(place)).collect();
    Map { tabs, places, ..map }
}

/// A page with what a request saw and used on it.
fn grown(place: Option<&Place>, visit: &Visit<'_>) -> Place {
    let old = place.cloned().unwrap_or_else(|| Place { called: visit.called.clone(), controls: Vec::new(), visits: 0 });
    let row = Sign { kind: Kind::Row, name: String::new() };
    let rows = visit.led.iter().any(|(sign, _)| *sign == row).then_some(&row);
    let stand = |sign: &Sign| visit.seen.iter().rev().find_map(|(sketch, _)| sketch.controls.get(sign));
    // a name of his counts only where it was known before he used it
    let is_known = |sign: &Sign| old.controls.iter().any(|control| control.sign == *sign);
    let seen = visit.seen.iter().flat_map(|(sketch, _)| &sketch.controls).filter(|(sign, stand)| !stand.is_his || is_known(sign)).map(|(sign, _)| sign);
    let there: BTreeSet<&Sign> = seen.chain(visit.used.iter().copied().filter(|sign| sign.kind != Kind::Tab)).chain(rows).collect();
    let controls = there.iter().map(|sign| {
        let known = old.controls.iter().find(|control| control.sign == **sign);
        let states = visit.seen.iter().filter(|(sketch, _)| sketch.controls.contains_key(*sign)).map(|(sketch, _)| sketch.state);
        Control {
            sign: (*sign).clone(),
            edge: stand(sign).map(|Stand { edge, .. }| *edge).or(known.map(|known| known.edge)).unwrap_or(Edge::Page),
            is_up: known.is_some_and(|known| known.is_up) || visit.seen.iter().any(|(sketch, is_at_top)| *is_at_top && sketch.controls.contains_key(*sign)),
            visits: (known.map_or(0, |known| known.visits) + 1).min(MOST_VISITS),
            is_proven: visit.used.contains(sign) || known.is_some_and(|known| known.is_proven),
            missed: 0,
            seen: known.map(|known| known.seen.clone()).unwrap_or_default().into_iter().chain(states).collect(),
            leads_to: visit.led.iter().rfind(|(other, _)| other == *sign).map(|(_, to)| to.clone()).or_else(|| known.and_then(|known| known.leads_to.clone())),
        }
    });
    let kept = old.controls.iter().filter(|control| !there.contains(&control.sign)).cloned();
    let mut controls: Vec<Control> = controls.chain(kept).collect();
    // what is new comes before what only stood there once before, or a full page would never learn
    controls.sort_by_key(|control| std::cmp::Reverse((control.is_proven, there.contains(&control.sign), control.visits)));
    controls.truncate(MOST_CONTROLS);
    Place { called: old.called, controls, visits: (old.visits + 1).min(MOST_VISITS) }
}

fn print(names: &[&str]) -> String {
    let names: Vec<String> = names.iter().map(|name| fold(name)).collect();
    Sha256::digest(names.join("|")).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What is known of a bar with names that nobody can vouch for, after one more request.
fn bar(map: &Map, sketches: &[&Sketch]) -> Option<Bar> {
    let prints: Vec<(String, Option<String>)> = sketches.iter().filter(|sketch| sketch.choice.is_none() && !sketch.tabs.is_empty())
        .map(|sketch| (print(&sketch.tabs.iter().map(|tab| tab.name.as_str()).collect::<Vec<_>>()), sketch.tab.as_ref().map(|tab| print(&[&tab.name])))).collect();
    let Some((last, _)) = prints.last() else { return map.bar.clone() };
    let is_doubtful = sketches.iter().flat_map(|sketch| &sketch.tabs).any(|tab| !is_of_interfaces(&tab.name));
    let pages = || prints.iter().filter(|(print, _)| print == last).filter_map(|(_, tab)| tab.clone());
    let old = map.bar.as_ref().filter(|bar| bar.print == *last);
    let is_enough = old.is_some_and(Bar::is_vouched_for);
    is_doubtful.then(|| match old {
        Some(old) if is_enough => old.clone(),
        Some(old) => Bar { print: last.clone(), visits: old.visits + 1, pages: old.pages.iter().cloned().chain(pages()).collect() },
        None => Bar { print: last.clone(), visits: 1, pages: pages().collect() },
    })
}

impl Bar {
    fn is_vouched_for(&self) -> bool {
        self.visits >= ENOUGH_VISITS && self.pages.len() >= 2
    }
}

/// The tabs in the order in which they were seen last, and those that were not seen behind them.
fn all_tabs(map: &Map, sketches: &[&Sketch], is_vouched_for: bool) -> Vec<Tab> {
    let is_app_s = |named: &&Named| named.is_plain() || map.has_tab(&named.name) || (is_vouched_for && !named.is_his);
    let seen: Vec<Tab> = sketches.iter().max_by_key(|sketch| sketch.tabs.len()).into_iter()
        .flat_map(|sketch| sketch.tabs.iter().filter(is_app_s).map(|named| Tab { name: named.name.clone(), is_declared: sketch.choice.is_none(), missed: 0 })).collect();
    let others = map.tabs.iter().filter(|tab| !seen.iter().any(|other| fold(&other.name) == fold(&tab.name))).cloned();
    let mut tabs: Vec<Tab> = seen.iter().cloned().chain(others).collect();
    tabs.truncate(MOST_TABS);
    tabs
}

fn with_visits(map: &Map, visits: &[Visit<'_>], sketches: &[&Sketch], today: Date) -> Map {
    let bar = bar(map, sketches);
    let tabs = all_tabs(map, sketches, bar.as_ref().is_some_and(Bar::is_vouched_for));
    // pages that have shown their heading since are not called by their button any more
    let new_name = |called: &Called| visits.iter().find(|visit| visit.replaces.as_ref().is_some_and(|old| old.is(called))).map_or_else(|| called.clone(), |visit| visit.called.clone());
    let is_tab = |sign: &Sign| sign.kind == Kind::Button && tabs.iter().any(|tab| !tab.is_declared && tab.name == sign.name);
    let renamed = |place: &Place| Place {
        called: new_name(&place.called),
        controls: place.controls.iter().filter(|control| !is_tab(&control.sign)).map(|control| Control { leads_to: control.leads_to.as_ref().map(new_name), ..control.clone() }).collect(),
        visits: place.visits,
    };
    let places: Vec<Place> = map.places.iter().filter(|place| map.place(&new_name(&place.called)).is_none_or(|other| std::ptr::eq(other, *place))).map(renamed).collect();
    let known = |called: &Called| places.iter().find(|place| place.called.is(called));
    let fresh: Vec<Place> = visits.iter().filter(|visit| visit.is_certain).map(|visit| grown(known(&visit.called), visit)).collect();
    let mut old: Vec<Place> = places.iter().filter(|place| !fresh.iter().any(|other| other.called.is(&place.called))).cloned().collect();
    old.sort_by_key(|place| std::cmp::Reverse(place.visits));
    let mut places: Vec<Place> = fresh.into_iter().chain(old).take(MOST_PLACES).collect();
    places.sort_by(|a, b| b.visits.cmp(&a.visits).then_with(|| a.called.cmp(&b.called)));
    reachable(Map { app: map.app.clone(), tabs, bar, places, last: today })
}

/// Without the pages that are known only by a button that leads elsewhere now, or is gone.
fn reachable(map: Map) -> Map {
    let leads: Vec<&Called> = map.places.iter().flat_map(|place| &place.controls).filter_map(|control| control.leads_to.as_ref()).collect();
    let is_reached = |place: &&Place| !matches!(place.called, Called::Behind { .. }) || leads.iter().any(|to| to.is(&place.called));
    if map.places.iter().all(|place| is_reached(&place)) {
        return map;
    }
    let places: Vec<Place> = map.places.iter().filter(is_reached).cloned().collect();
    reachable(Map { places, ..map })
}

/// Everything that was seen of an app, also on pages of which nobody can say which they are.
fn sketches<'a>(way: &'a [Step], app: &str) -> Vec<&'a Sketch> {
    way.iter().filter_map(|step| if let Step::Saw(sketch) = step { Some(sketch) } else { None }).filter(|sketch| sketch.app == app).collect()
}

/// The atlas after a request that ended well.
pub fn learned(atlas: &Atlas, way: &[Step], today: Date) -> Atlas {
    let way = read(atlas, way);
    let mut visits = visits(atlas, &way);
    let after = |map: &Map, visits: &[Visit<'_>]| {
        let sketches = sketches(&way, &map.app);
        with_visits(&checked(map, visits, &sketches), visits, &sketches, today)
    };
    let known: Vec<Map> = atlas.maps.iter().map(|map| visits.remove(map.app.as_str()).map_or_else(|| map.clone(), |visits| after(map, &visits))).collect();
    let new = visits.iter().map(|(app, visits)| after(&Map::new(app, today), visits));
    let mut maps: Vec<Map> = new.chain(known).filter(|map| !map.tabs.is_empty() || map.bar.is_some() || map.places.iter().any(|place| !place.controls.is_empty())).collect();
    if maps.len() > MOST_MAPS {
        maps.sort_by_key(|map| std::cmp::Reverse(map.last));
        maps.truncate(MOST_MAPS);
    }
    Atlas { maps }
}

/// The atlas after a request that failed: nothing is learned from it, but what is not there any more may be the reason.
pub fn doubted(atlas: &Atlas, way: &[Step]) -> Atlas {
    let way = read(atlas, way);
    let visits = visits(atlas, &way);
    let maps = atlas.maps.iter().map(|map| visits.get(map.app.as_str()).map_or_else(|| map.clone(), |visits| reachable(checked(map, visits, &sketches(&way, &map.app)))));
    Atlas { maps: maps.collect() }
}

/// How often its pages were seen.
pub(super) fn visits_of(map: &Map) -> u32 {
    map.places.iter().map(|place| place.visits).sum()
}

// Forgetting

pub fn forgotten(atlas: &Atlas, app: &str) -> Atlas {
    Atlas { maps: atlas.maps.iter().filter(|map| map.app != app).cloned().collect() }
}

/// The atlas without whatever is called like something that is his after all.
pub fn without(atlas: &Atlas, his: &Said) -> Atlas {
    // the same names stand on page after page and in app after app, so each is held against what is his once
    let names: HashSet<&str> = if his.is_empty() { HashSet::new() } else { atlas.maps.iter().flat_map(Map::names).collect() };
    let theirs: HashSet<&str> = names.into_iter().filter(|name| his.has(name)).collect();
    let is_theirs = |name: &str| theirs.contains(name);
    let is_his = |called: &Called| called.names().into_iter().any(is_theirs);
    let control = |control: &Control| Control { leads_to: control.leads_to.clone().filter(|to| !is_his(to)), ..control.clone() };
    let place = |place: &Place| Place { controls: place.controls.iter().filter(|control| !is_theirs(&control.sign.name)).map(control).collect(), ..place.clone() };
    let map = |map: &Map| reachable(if map.names().any(is_theirs) {
        Map {
            tabs: map.tabs.iter().filter(|tab| !is_theirs(&tab.name)).cloned().collect(),
            places: map.places.iter().filter(|other| !is_his(&other.called)).map(place).collect(),
            ..map.clone()
        }
    } else {
        map.clone()
    });
    Atlas { maps: atlas.maps.iter().map(map).collect() }
}

// Telling

impl Control {
    fn is_told(&self) -> bool {
        self.is_proven || self.visits >= ENOUGH_VISITS || matches!(self.sign.kind, Kind::Tab | Kind::Row)
    }

    fn describe(&self) -> String {
        let what = match self.sign.kind {
            Kind::Row => "a row".to_owned(),
            Kind::Field if self.sign.name.is_empty() => "one field to write into".to_owned(),
            kind => format!("{} \"{}\"", kind.name(), self.sign.name),
        };
        let needs_text = self.sign.kind == Kind::Button && !self.seen.is_empty() && self.seen.iter().all(|state| state.is_written);
        let when = if needs_text { " once something is written" } else { "" };
        let leads = match &self.leads_to {
            None => String::new(),
            Some(Called::Row(_)) if self.sign.kind == Kind::Row => " opens its page".into(),
            // the page says itself which button that is
            Some(Called::Behind { .. }) => " opens a page".into(),
            Some(to) => format!(" opens {}", to.name()),
        };
        format!("{what}{when}{leads}")
    }
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Tab => "tab",
            Self::Search => "search",
            Self::Field => "field",
            Self::Switch => "switch",
            Self::Button => "button",
            Self::Row => "row",
        }
    }
}

/// Whoever took a map for all there is would stop one page too early.
pub const NOT_ALL: &str = "(not in this map: filters, lists and buttons inside the pages, which have their usual names)";

/// The map of an app as the model reads it, the pages that were used most first. `None` if there is nothing to tell yet.
pub fn describe(atlas: &Atlas, app: &str, app_name: &str) -> Option<String> {
    let map = atlas.maps.iter().find(|map| map.app == app)?;
    let tabs: Vec<String> = map.tabs.iter().map(|tab| format!("\"{}\"", disarm(&tab.name))).collect();
    let tabs = if tabs.is_empty() { String::new() } else { format!("\ntabs: {}", tabs.join(", ")) };
    let (start, end) = (format!("<map>\n{}{tabs}", disarm(app_name)), format!("\n{NOT_ALL}\n</map>"));
    let mut places: Vec<&Place> = map.places.iter().filter(|place| place.controls.iter().any(Control::is_told)).collect();
    places.sort_by_key(|place| std::cmp::Reverse(place.visits));
    let text = places.iter().fold(start, |text, place| {
        let mut controls: Vec<&Control> = place.controls.iter().filter(|control| control.is_told()).collect();
        controls.sort_by_key(|control| std::cmp::Reverse((control.is_proven, control.visits)));
        let room = LONGEST_TOLD.saturating_sub(text.chars().count() + end.chars().count());
        // what does not fit is left out, the least used first
        let lines = (1..=controls.len()).rev().map(|many| format!("\n{}: {}", disarm(&place.called.name()), controls[..many].iter().map(|control| disarm(&control.describe())).collect::<Vec<_>>().join("; ")));
        match lines.into_iter().find(|line| line.chars().count() <= room) {
            Some(line) => text + &line,
            None => text,
        }
    });
    (!tabs.is_empty() || !places.is_empty()).then(|| text + &end)
}

/// What others know about an app, compiled in: its bundle id, its name under the icon, and the file (`mac/apps/README.md`, which a test holds them to).
const APP_FACTS: &[(&str, &str, &str)] = &[
    ("com.apple.mobilenotes", "Notes", include_str!("../../apps/com.apple.mobilenotes.txt")),
    ("com.apple.reminders", "Reminders", include_str!("../../apps/com.apple.reminders.txt")),
    ("com.apple.mobilesafari", "Safari", include_str!("../../apps/com.apple.mobilesafari.txt")),
];

/// It is content of others like everything else in a map, and none of its brackets can close the frame.
fn reference(facts: &str) -> String {
    format!("What others know about it, perhaps out of date:\n{}", disarm(facts.trim()).replace('<', "‹").replace('>', "›"))
}

/// A map is learned on this phone, and what others know comes with the program: each is told by itself, once in a conversation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToldPart {
    Learned(String),
    Reference(&'static str),
}

/// What a conversation has heard of the apps.
pub type Told = BTreeSet<ToldPart>;

/// The learned maps of these apps, each its bundle id and its name, that nobody has heard yet in this conversation,
/// and who has heard what then.
pub fn tell(atlas: &Atlas, apps: &[(&str, &str)], told: &Told) -> (String, Told) {
    apps.iter().fold((String::new(), told.clone()), |(text, mut told), (app, name)| match describe(atlas, app, name) {
        Some(map) if told.insert(ToldPart::Learned((*app).to_owned())) => (format!("{text}{map}\n"), told),
        _ => (text, told),
    })
}

/// The map of an app that he named and, in the same frame, what others know about it.
pub fn tell_named(atlas: &Atlas, app: &str, name: &str, told: &Told) -> (String, Told) {
    let (map, mut told) = tell(atlas, &[(app, name)], told);
    let Some((id, _, facts)) = APP_FACTS.iter().find(|(id, ..)| *id == app) else { return (map, told) };
    if !told.insert(ToldPart::Reference(id)) {
        return (map, told);
    }
    let start = map.strip_suffix("</map>\n").unwrap_or("<map>\n");
    (format!("{start}{}\n</map>\n", reference(facts)), told)
}

#[cfg(test)]
mod app_facts_format;

#[cfg(test)]
mod one_by_one;

#[cfg(test)]
pub(crate) mod tests;
