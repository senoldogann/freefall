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
use crate::core::screen::Screen;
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
    // also what he has to agree to first: an app that is to be removed is not opened for it
    let lines = abilities::known(words, &[], catalog).or_else(|| abilities::opening(words, &[], catalog));
    let is_named = || words.split_whitespace().count() > 1 && seen.and_then(|seen| seen.page(words)).is_some_and(|page| abilities::at_hand(words, page).is_some());
    let is_known = super::known(words, *mode, catalog).is_some() || (lines.is_none() && is_named());
    if let Some(app) = to_open(words, lines.as_deref(), *opened, catalog) {
        let bundle_id = app.bundle_id.clone();
        return Next { is_known, opens: Some(bundle_id.clone()), op: Some(BridgeOp::Open { bundle_id, link: None }) };
    }
    let is_due = opened.is_none() && has_use_for_page(lines.as_deref()) && since_look.is_none_or(|since| since >= AGAIN);
    Next { is_known, opens: None, op: is_due.then(|| BridgeOp::ReadFront { skeleton: Skeleton::default(), asks_for_code: false, until: Until::Now }) }
}
