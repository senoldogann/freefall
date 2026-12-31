//! What can be done while the owner still speaks, so that he waits for less once he is done: the page he looks at is read, the app he names opens, and the app
//! hears that a sentence is understood already. The service decides by the same functions (`serve.rs`, `serve/afar.rs`).

use std::time::Duration;

use serde::Serialize;

use crate::abilities::{self, Deed, Work};
use crate::ax::Skeleton;
use crate::bridge::{BridgeOp, BridgeReply};
use crate::core::action::{self, Action};
use crate::core::catalog::{App, Catalog};
use crate::core::conceal;
use crate::core::guard::{self, Mode};
use crate::core::screen::{Screen, is_named};
use crate::core::words::fold;
use crate::language::Language;
use crate::watch::Until;

/// A page that was read no longer ago than this is what he looks at while he speaks.
pub const FRESH: Duration = Duration::from_millis(1500);
/// While he goes on speaking it is read again after this long.
pub const AGAIN: Duration = Duration::from_millis(900);

/// The phone only has to be told, and an app that he wants closed does not have to come to the front first.
pub fn is_deed(lines: &[String]) -> bool {
    lines.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Deed(_))))
}

/// It only goes to a page of this name, which many apps have.
pub fn is_page(lines: &[String]) -> bool {
    lines.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Deed(Deed { work: Work::Page(_), .. }))))
}

/// The app somebody talks about can open before the sentence is over, unless it was `opened` for this sentence already. `known`: the lines of what he has
/// said so far, if nobody has to think about that.
pub fn to_open<'a>(words: &str, known: Option<&[String]>, opened: Option<&str>, catalog: &'a Catalog) -> Option<&'a App> {
    if known.is_some_and(is_deed) { None } else { catalog.mentioned(words).filter(|app| opened != Some(app.bundle_id.as_str())) }
}

/// Whether what he looks at matters for it: to whoever thinks, or as a page of this name in the settings.
pub fn has_use_for_page(known: Option<&[String]>) -> bool {
    known.is_none_or(|lines| !is_deed(lines) || is_page(lines))
}

/// Whether a page that was read so long ago is still what he looks at. One he asks for a code on is read again, because codes were taken out of it.
pub fn is_his(page: &Screen, age: Duration, words: &str) -> bool {
    age < FRESH && page.bundle_id != guard::OWN && !conceal::asks_for_code(words)
}

/// A page as the tunnel has read it, and how long ago that began.
pub struct Seen {
    pub reply: BridgeReply,
    pub age: Duration,
}

impl Seen {
    pub fn page(&self, words: &str) -> Option<&Screen> {
        let BridgeReply::Screen { screen, .. } = &self.reply else { return None };
        is_his(screen, self.age, words).then_some(screen)
    }
}

/// Where the app is with a sentence that is still being said.
pub struct Hearing<'a> {
    /// Nothing yet if he has only just called.
    pub words: &'a str,
    pub mode: Mode,
    pub seen: Option<&'a Seen>,
    /// So long ago the last look began.
    pub since_look: Option<Duration>,
    pub opened: Option<&'a str>,
}

/// What he points at is on the page before him, so that has to stay. "Bu akşam" costs only the time that was to be saved.
const POINTING: [&str; 21] = [
    "bu", "bunu", "buna", "bunun", "bunda", "bundan", "bunlari", "bunlara", "burada", "buradaki", "buradan", "buraya", "burayi", "su", "sunu", "suna", "sunun", "sundan", "surada", "suradaki", "oradaki",
];
/// A name with one of these is where something is to be done, whatever the verb will be.
const WHERE: [&str; 8] = ["de ", "da ", "te ", "ta ", "den ", "dan ", "ten ", "tan "];

/// Whether the app he names can open although the verb is still to come, as always in Turkish: he may want it closed or removed, or mean something of that name on
/// his page. The service does not ask this yet and opens it at once.
fn may_open_now(app: &App, words: &str, page: Option<&Screen>, catalog: &Catalog) -> bool {
    let folded = fold(words);
    if folded.split_whitespace().any(|word| POINTING.contains(&word)) {
        return false;
    }
    let names = [Some(app.name.as_str()), catalog.name(&app.bundle_id)];
    if page.is_some_and(|page| page.items.iter().any(|item| !item.role.is_passive() && item.is_enabled && names.iter().flatten().any(|name| is_named(item, name)))) {
        return false;
    }
    let Some((before, last)) = words.trim_end().rsplit_once(char::is_whitespace).or(Some(("", words))) else { return false };
    let last = fold(last);
    let is_named_before = catalog.mentioned(before).is_some_and(|named| named.bundle_id == app.bundle_id);
    if is_named_before { !last.trim_start().starts_with("uygulama") } else { WHERE.iter().any(|ending| last.ends_with(ending)) }
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Next {
    /// Nobody has to think about what he has said so far, so nobody waits long whether more comes.
    pub is_known: bool,
    /// This app is opened by `op`, and what was seen before that is over.
    pub opens: Option<String>,
    /// For the hands. If it opens nothing, it reads the page.
    pub op: Option<BridgeOp>,
}

pub fn next(hearing: &Hearing<'_>, catalog: &Catalog) -> Next {
    let Hearing { words, mode, seen, since_look, opened } = hearing;
    let looks = || BridgeOp::ReadFront { skeleton: Skeleton::default(), asks_for_code: false, until: Until::Now, picture: false };
    // which app he means, and whether he is done, only Turkish endings tell here
    if Language::now() == Language::English {
        return Next { is_known: false, opens: None, op: since_look.is_none_or(|since| since >= AGAIN).then(looks) };
    }
    // also what he has to agree to first: an app that is to be removed is not opened for it
    let lines = abilities::known(words, &[], catalog).or_else(|| abilities::opening(words, &[], catalog));
    let page = seen.and_then(|seen| seen.page(words));
    let is_on_his_page = lines.is_none() && page.is_some_and(|page| abilities::is_told_to_press(words, page));
    let is_known = is_on_his_page || super::known(words, *mode, catalog).is_some();
    if let Some(app) = to_open(words, lines.as_deref(), *opened, catalog).filter(|app| !is_on_his_page && may_open_now(app, words, page, catalog)) {
        let bundle_id = app.bundle_id.clone();
        return Next { is_known, opens: Some(bundle_id.clone()), op: Some(BridgeOp::Open { bundle_id, link: None }) };
    }
    let is_due = opened.is_none() && has_use_for_page(lines.as_deref()) && since_look.is_none_or(|since| since >= AGAIN);
    Next { is_known, opens: None, op: is_due.then(looks) }
}
