//! Finding on the page what a line speaks of, by its number or its name.

use std::time::Duration;

use futures_util::future::join_all;
use tokio::time::Instant;

use super::page::is_another_page;
use super::{ARRIVAL, Agent, PATIENCE, QUIET, QUIET_SCROLL, Refusal, Stop, Trace, missing, refuse};
use crate::ax::{self, AxError, ObjectRef};
use crate::core::action::{Aim, Direction};
use crate::core::atlas::Step;
use crate::core::calendar;
use crate::core::guard::{self, Risk};
use crate::core::proof::finds_nothing;
use crate::core::screen::{self, Found, Item, Role, Screen};
use crate::core::stakes;
use crate::core::words::fold;
use crate::phone::Spot;
use crate::ports::{Device, Mind};

pub(super) const MOST_PAGES: usize = 12;

/// What the search of an app is asked for by; every other name for it is found, too.
const SEARCH: &str = "Ara";

/// How long a name may take to appear where something else can be tried if it does not.
const GLIMPSE: Duration = Duration::from_millis(300);

/// So long a page counts as sliding on which only something was selected. A row of a list is selected for a moment, too, before its page comes. The
/// number is a guess until a phone has shown it.
pub(super) const QUIET_IN_PLACE: Duration = Duration::from_millis(250);

/// Scrolling for a name ends after this long: a list of settings is through by then, and a feed has no end.
pub(super) const LONGEST_SEARCH: Duration = Duration::from_millis(2500);

/// Whether nothing came and nothing went since the last press, so that at most something was selected. On the web no page slides over another one: there a clock may be
/// written anew every second and "saved" may come below an answer, as long as all that can be pressed is still there.
pub(super) fn stays_in_place(before: &Screen, now: &Screen) -> bool {
    let missing = |one: &Screen, other: &Screen| one.items.iter().filter(|item| other.items.iter().all(|there| there.object != item.object)).cloned().collect::<Vec<_>>();
    missing(before, now).iter().all(|item| item.is_web && item.role.is_passive()) && missing(now, before).iter().all(|item| item.is_web)
}

/// Whether a choice was made on a page of the web, and the page stays where it is. "Sending" below a button that was pressed is no such thing: there another page is on its way.
pub(super) fn was_chosen(before: &Screen, now: &Screen) -> bool {
    let is_another = |old: &Item, new: &Item| old.object == new.object && !new.role.takes_text() && (old.is_selected, &old.value) != (new.is_selected, &new.value);
    stays_in_place(before, now) && now.items.iter().filter(|item| item.is_web && !item.role.is_passive()).any(|new| before.items.iter().any(|old| is_another(old, new)))
}

/// What came of looking for a name on the whole page.
pub(super) enum Sought {
    Here(Item),
    /// It was looked through from its top to its end.
    Nowhere,
    /// The same of a page of the web, as much of it as there is by now: a list may load more for whoever comes to its end.
    NotLoaded,
    /// Nobody saw the end of it, or what stands above.
    NotSoFar,
}

/// A way down a page.
struct Descent {
    found: Option<Item>,
    pages: usize,
    /// There was nothing more below, and not only no more time.
    has_ended: bool,
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    pub(super) async fn locate(&mut self, aim: &Aim, seen: &Screen, may_go_back: bool) -> Result<Item, Stop> {
        match aim {
            Aim::Number(number) => {
                let Some(wanted) = number.checked_sub(1).and_then(|index| seen.items.get(index)) else {
                    return refuse(format!("there is no item {number}"));
                };
                // a number is from the page the model saw, which must not be mistaken for one that is just leaving
                self.rest().await?;
                let is_it = |item: &&Item| item.object == wanted.object && item.label == wanted.label;
                if !self.now.items.iter().any(|item| is_it(&item)) && self.out.iter().any(|item| is_it(&item)) {
                    self.bring(wanted.object).await?;
                    self.rest().await?;
                }
                match self.now.items.iter().find(is_it).or_else(|| screen::relocate(wanted, &self.now)) {
                    Some(item) => Ok(item.clone()),
                    None => refuse(format!("item {number} is gone")),
                }
            }
            Aim::Name(name) => {
                // what was read further up or down on this page need not be waited for, unless something may come of it for good: a page that is just coming goes before that. A box waits for nobody,
                // whatever words are on it
                let is_for_good = (stakes::is_grave(name) || guard::risk_of_control(name, &self.now).is_some()) && self.known_tick(aim, seen).is_none();
                // a mere text of that name on the screen is not what is meant where something else is called the same: "A1" stands before a paragraph and beside its list
                let is_here = match screen::find_to_press(name, &self.now) {
                    _ if self.is_named_only_out_of_sight(name) => false,
                    Found::None => false,
                    Found::One(item) => !item.role.is_passive(),
                    Found::Several(_) => true,
                };
                let is_ticked = self.moving.as_ref().is_some_and(|moving| moving.is_tick);
                let has_come = self.moving.as_ref().is_some_and(|moving| is_another_page(&moving.from, &self.now)) && !self.now.is_loading;
                if !is_for_good && !is_here && let Some(item) = self.bring_back(name).await? {
                    return Ok(item);
                }
                // Nor is anything on its way where something was only ticked. Some pages write everything anew for that, and what stands further up and down has to be asked for once more: it was
                // waited for 0.9 s each time (five times in a shopping plan on the phone, 2026-12-31)
                // And where another page has come already nothing of the old one can be meant any more: each of nine lamps further down a list was waited for (a shop in a simulator, 2026-12-31)
                let asked = if (is_ticked || has_come) && !is_for_good && !is_here { self.ask_the_page(name).await? } else { None };
                if let Some(Sought::Here(item)) = asked {
                    return Ok(item);
                }
                // on a page that whoever thinks has seen at rest, and on which nothing was done since, nothing is on its way
                let is_at_rest = !self.is_unseen && self.moving.is_none();
                let appeared = match self.appears(name, if may_go_back || is_at_rest { GLIMPSE } else { PATIENCE }).await {
                    Err(Stop::Refused(_)) if self.is_named_only_out_of_sight(name) => None,
                    appeared => appeared?,
                };
                if let Some(item) = appeared {
                    return self.under_its_heading(item, name).await;
                }
                if is_for_good && let Some(item) = self.bring_back(name).await? {
                    return Ok(item);
                }
                // as it is before anything is moved, so that its map learns what is not there any more
                self.survey();
                if self.now.items.is_empty() {
                    // what has not come by now is not waited for once more
                    self.moving = None;
                }
                // somebody his contacts do not know is searched once in the app, and only where it has no search its list is gone through
                let has_search = self.now.items.iter().any(|item| item.role == Role::Search);
                if (may_go_back || has_search) && self.strangers.contains(name) {
                    match self.search_a_stranger(name).await {
                        Ok(Some(item)) => return Ok(item),
                        Ok(None) => {
                            self.only_in_other_order(name)?;
                            self.steps.push(Step::Missed(name.clone()));
                            return refuse(format!("neither the contacts this phone may look into nor the search of {} have anybody called \"{name}\"; end with fail and say that nobody of that name was found", self.now.app));
                        }
                        Err(Stop::Refused(_)) => {}
                        Err(stop) => return Err(stop),
                    }
                }
                if may_go_back && let Some(item) = self.further_back(name, |_, _| true).await? {
                    return Ok(item);
                }
                let sought = match asked.filter(|_| is_ticked) {
                    Some(sought) => sought,
                    // more of a page that has only just come may be there by now
                    None => self.search(name).await?,
                };
                if let Sought::Here(item) = sought {
                    return Ok(item);
                }
                self.only_in_other_order(name)?;
                let nearest = screen::nearest(name, self.now.items.iter().chain(&self.out)).map(|item| format!("; nearest to it is \"{}\"", item.label)).unwrap_or_default();
                // of what may still come its map does not learn that it is missing
                match sought {
                    Sought::NotSoFar => return missing(format!("there is no \"{name}\" on the part of this page that was looked through, and the page goes on. If it should be there, use the app's own search, or read down 5")),
                    Sought::NotLoaded => return missing(format!("there is no \"{name}\" on this page, not even further down{nearest}. Only a list may load more for whoever reads it to its end: if this is one, read down 5")),
                    Sought::Here(_) | Sought::Nowhere => {}
                }
                self.steps.push(Step::Missed(name.clone()));
                missing(format!("there is no \"{name}\" on this page, not even further down{nearest}"))
            }
        }
    }

    /// Whether what a line named was gone when it was to be pressed, because something else took its place: results that of the list in which it stood, or the same thing written anew. By its name
    /// it is found once more then.
    pub(super) async fn has_made_way<T>(&mut self, aim: &Aim, tried: &Result<T, Stop>) -> Result<bool, Stop> {
        let Err(Stop::Refused(Refusal { trace: Trace::Gone(object), .. })) = tried else { return Ok(false) };
        if matches!(aim, Aim::Number(_)) {
            return Ok(false);
        }
        self.now = self.glance().await?;
        // what is still there may have been pressed all the same
        Ok(!self.now.items.iter().any(|item| item.object == *object))
    }

    /// Whether something that was read further up or down is called just so and nothing on the screen is: "Oct" is the box below, and not "Move Oct–Dec down" (an exam in a simulator, 2026-12-31).
    pub(super) fn is_named_only_out_of_sight(&self, name: &str) -> bool {
        let is_named = |item: &Item| !item.role.is_passive() && screen::is_named(item, name);
        self.out.iter().any(is_named) && !self.now.items.iter().any(is_named)
    }

    /// What was seen further up or down on this page under this name, if it was one thing only.
    async fn bring_back(&mut self, name: &str) -> Result<Option<Item>, Stop> {
        loop {
            let out = Screen { items: self.out.clone(), ..Screen::default() };
            let meant: Vec<ObjectRef> = match screen::find_to_press(name, &out) {
                Found::None => return Ok(None),
                Found::One(item) if self.bring(item.object).await? => return self.appears(name, GLIMPSE).await,
                Found::One(item) => vec![item.object],
                Found::Several(items) => items.iter().map(|item| item.object).collect(),
            };
            // what a page has written anew since stands there twice: as it was, and as it is
            let is_there = join_all(meant.iter().map(|object| ax::is_there(self.phone.eyes(), *object))).await.into_iter().collect::<Result<Vec<bool>, AxError>>()?;
            let gone: Vec<ObjectRef> = meant.into_iter().zip(is_there).filter(|(_, is_there)| !is_there).map(|(object, _)| object).collect();
            if gone.is_empty() {
                return Ok(None);
            }
            self.out.retain(|item| !gone.contains(&item.object));
        }
    }

    /// A heading cannot be pressed, and on a page of the web the button at the end of a form is often called like the heading above it. While only the heading was on the screen, it was
    /// said to be pressed (2026-12-31).
    async fn under_its_heading(&mut self, item: Item, name: &str) -> Result<Item, Stop> {
        if item.role != Role::Title || !item.is_web {
            return Ok(item);
        }
        self.look_beyond(Direction::Down).await?;
        Ok(self.bring_back(name).await?.unwrap_or(item))
    }

    /// "Kapıcı Hasan" may stand there as "Hasan Kapıcı", which only whoever thinks can tell to be the same.
    fn only_in_other_order(&self, name: &str) -> Result<(), Stop> {
        match screen::find_in_other_order(name, &self.now) {
            Some(item) => missing(format!("there is no \"{name}\", only \"{}\"; use its number if that is who or what is meant", item.label)),
            None => Ok(()),
        }
    }

    /// For somebody the contacts do not know: the app's own search is tried once for that name instead of its list being walked.
    /// The same words are not searched twice; another spelling is another search.
    async fn search_a_stranger(&mut self, name: &str) -> Result<Option<Item>, Stop> {
        if self.searches.iter().any(|(app, words)| *app == self.now.bundle_id && *words == fold(name)) {
            return Ok(None);
        }
        self.search_here(name).await?;
        self.rest().await?;
        self.appears(name, Duration::ZERO).await
    }

    /// An app opens where it was left, so its first page may be a few steps back.
    async fn further_back(&mut self, name: &str, is_meant: fn(&Item, &Screen) -> bool) -> Result<Option<Item>, Stop> {
        for _ in 0..4 {
            if !self.back().await? {
                break;
            }
            if let Some(item) = self.appears(name, GLIMPSE).await?.filter(|item| is_meant(item, &self.now)) {
                return Ok(Some(item));
            }
            self.survey();
        }
        Ok(None)
    }

    /// The search of an app, or what leads to it. It stands in a bar, above a list, or since iOS 26 at the lower edge, so a long
    /// list is gone through downwards when it is not in sight. An app that was left on somebody's card has a button there that is
    /// called the same and calls him.
    pub(super) async fn way_to_search(&mut self) -> Result<Item, Stop> {
        let searches = |item: &Item, screen: &Screen| guard::risk_of_item(item, screen) != Some(Risk::Call);
        if let Some(item) = self.appears(SEARCH, GLIMPSE).await?.filter(|item| searches(item, &self.now)) {
            return Ok(item);
        }
        self.survey();
        if let Some(item) = self.further_back(SEARCH, searches).await? {
            return Ok(item);
        }
        self.scroll_to_top().await?;
        if let Some(item) = self.appears(SEARCH, GLIMPSE).await?.filter(|item| searches(item, &self.now)) {
            return Ok(item);
        }
        // a search at the lower edge is not on the first screen of a long list
        if let Some(item) = self.search_further_down(SEARCH).await?.found.filter(|item| searches(item, &self.now)) {
            return Ok(item);
        }
        self.steps.push(Step::Missed(SEARCH.into()));
        refuse(format!("{} shows no search here; look on its pages", self.now.app))
    }

    /// The field that a line speaks of. Of a page that whoever thinks has seen it knows the names, also those further down, and iOS lets no key into a field for a day or a time. So the
    /// only field on the screen is not meant by every name there: on a long form the mail address and the day of birth were written over the name, and each line was told to be done (2026-12-31).
    pub(super) async fn field_meant(&mut self, aim: &Aim, text: &str, seen: &Screen, may_go_back: bool) -> Result<Item, Stop> {
        let only = self.only_field(aim);
        // in an app, and on a page that nobody has seen yet, the name is a guess, and what somebody has written already is not written over for a guess
        let is_free = |only: &Item| only.role == Role::Search || only.value.is_empty();
        let is_guess = |only: &Item| !only.is_web || is_free(only) && seen.items.iter().all(|item| item.object != only.object);
        if let Some(only) = only.iter().find(|only| is_guess(only) || matches!(aim, Aim::Name(name) if screen::is_named(only, name))) {
            return Ok(only.clone());
        }
        let found = match self.locate(aim, seen, may_go_back).await {
            Ok(item) => self.field_under(item).await,
            Err(problem) => Err(problem),
        };
        let takes = |item: &Item| item.role.takes_text() || item.role == Role::Button && item.is_web && calendar::is_moment(text);
        let is_alone = |only: &Item| self.out.iter().chain(&self.now.items).all(|item| !item.role.takes_text() || !item.is_web || item.object == only.object);
        match (found, only) {
            // it has another name on the page than for whoever thinks
            (Ok(item), Some(only)) if !takes(&item) && is_free(&only) && is_alone(&only) => Ok(only),
            (Err(Stop::Refused(_)), Some(only)) if is_free(&only) && is_alone(&only) => Ok(only),
            (found, _) => found,
        }
    }

    /// Where there is one place to write, that is the one the model means, however it calls it. A list with a search field is
    /// no such place: what was to go into a new note would only be looked for. Nor is the field with the address of a page: it always
    /// stands there, and what is written into it goes to a search engine.
    fn only_field(&self, aim: &Aim) -> Option<Item> {
        let Aim::Name(name) = aim else { return None };
        let speaks_of = |words: &[&str]| words.iter().any(|word| fold(name).contains(&format!(" {word}")));
        let is_browser = guard::is_browser(&self.now.bundle_id);
        if is_browser && speaks_of(&["adres", "address", "url"]) {
            return None;
        }
        let is_search = speaks_of(&["ara", "bul", "search"]);
        let mut fields = self.now.items.iter().filter(|item| item.role.takes_text() && (item.is_web || !is_browser));
        match (fields.next(), fields.next()) {
            (Some(only), None) if only.role != Role::Search || is_search => Some(only.clone()),
            _ => None,
        }
    }

    /// Nobody writes into a heading. The field it stands over is called the same, and may begin below the edge of the screen.
    async fn field_under(&mut self, item: Item) -> Result<Item, Stop> {
        if !item.role.is_passive() || !self.scroll(Direction::Down, false).await? {
            return Ok(item);
        }
        Ok(self.now.items.iter().find(|field| field.role.takes_text() && screen::is_named(field, &item.label)).cloned().unwrap_or(item))
    }

    /// Looks for a name on the screen until the page has held still for `hold`.
    async fn appears(&mut self, name: &str, hold: Duration) -> Result<Option<Item>, Stop> {
        let start = Instant::now();
        let mut still_since = start;
        loop {
            let found = screen::find_to_press(name, &self.now);
            let stays = self.moving.as_ref().is_some_and(|moving| stays_in_place(&moving.from, &self.now));
            let quiet = match &found {
                // what cannot be undone is not pressed on a page that may still make way
                Found::One(item) if stays && guard::risk_of_item(item, &self.now).is_none_or(|risk| risk == Risk::Setting) => QUIET_IN_PLACE,
                Found::None if stays => QUIET_IN_PLACE,
                _ => QUIET,
            };
            // while one page slides over the other, both can be read
            let is_sliding = self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < quiet);
            let is_leaving = |item: &Item| is_sliding && self.moving.as_ref().is_some_and(|moving| moving.from.items.iter().any(|old| old.object == item.object));
            // an app that is still starting shows nothing, which does not mean that something is missing on its page
            let is_blank = self.now.items.is_empty() && self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < ARRIVAL);
            // and a page of which a part is there may still get the rest
            let is_partial = self.now.is_on_its_way && self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < ARRIVAL);
            let is_over = (still_since.elapsed() >= hold && !self.now.is_loading && !is_blank && !is_partial) || start.elapsed() >= ARRIVAL;
            match found {
                Found::One(item) if is_leaving(item) => {}
                // "Sil" is not "Sil: Helsinki": what cannot be undone is pressed only under its own name
                Found::One(item) if !screen::is_named(item, name) && guard::risk_of_item(item, &self.now).is_some_and(|risk| risk != Risk::Setting) => {
                    return missing(format!("there is no \"{name}\", only \"{}\"; use its number or its full name if you mean that", item.label));
                }
                Found::One(item) => return Ok(Some(item.clone())),
                Found::Several(_) if is_sliding => {}
                Found::Several(items) => {
                    if items.iter().all(|item| item.label == items[0].label) {
                        return missing(format!("\"{}\" stands there {} times; find the one in the right row and use its number", items[0].label, items.len()));
                    }
                    let names: Vec<String> = items.iter().take(6).map(|item| format!("\"{}\"", item.label)).collect();
                    return missing(format!("several things fit: {}", names.join(", ")));
                }
                Found::None if is_over => return Ok(None),
                Found::None => {}
            }
            let left = if is_sliding { quiet.saturating_sub(self.moving.as_ref().map_or(quiet, |moving| moving.since.elapsed())) } else { hold.saturating_sub(still_since.elapsed()) };
            let next = self.glance_on(left).await?;
            let last = std::mem::replace(&mut self.now, next);
            // a clock that runs brings no name nearer: in an exam against the time each answer further down was waited for 3 s (on the phone, 2026-12-31)
            if !screen::reads_the_same_but_for_numbers(&self.now, &last) {
                still_since = Instant::now();
            }
        }
    }

    /// Scrolls down for a name, and if it is nowhere there back to the top, and down from there if the page did not begin at its top.
    async fn search(&mut self, name: &str) -> Result<Sought, Stop> {
        let without = |has_ended: bool| if has_ended { Sought::Nowhere } else { Sought::NotSoFar };
        let is_searched_for = screen::is_searched_for(&self.now, name);
        if is_searched_for && finds_nothing(&self.now) {
            return Ok(Sought::Nowhere);
        }
        if let Some(sought) = self.ask_the_page(name).await? {
            return Ok(sought);
        }
        let before = self.now.clone();
        let Descent { found, pages, has_ended } = self.search_further_down(name).await?;
        if let Some(item) = found {
            return Ok(Sought::Here(item));
        }
        // a talk opens at its end, and whoever reads it there must not find himself among old messages. A browser always shows a field, the one with the address
        let is_talk = pages == 0 && !guard::is_browser(&self.now.bundle_id) && self.now.items.iter().any(|item| item.role.takes_text() && item.role != Role::Search);
        // a finger on the bar above closes many a menu, so none goes there before something has moved
        if is_talk || !(pages > 0 || self.scroll(Direction::Up, false).await?) {
            return Ok(without(has_ended));
        }
        self.scroll_to_top().await?;
        if let Some(item) = self.appears(name, Duration::ZERO).await? {
            return Ok(Sought::Here(item));
        }
        // the results of a search are what they are: nobody goes through them twice
        if is_searched_for || screen::reads_much_the_same(&self.now, &before) {
            return Ok(without(has_ended));
        }
        let Descent { found, has_ended, .. } = self.search_further_down(name).await?;
        if let Some(item) = found {
            return Ok(Sought::Here(item));
        }
        self.scroll_to_top().await?;
        Ok(without(has_ended))
    }

    /// A page of the web is asked at once for what stands below the screen and above it, and the phone brings back what is called so. Scrolling for a name took up to 5 s, and in
    /// vain where it stood above the place at which the page was (2026-12-31). `None` where a page cannot be asked.
    async fn ask_the_page(&mut self, name: &str) -> Result<Option<Sought>, Stop> {
        if !self.now.items.iter().any(|item| item.is_web) {
            return Ok(None);
        }
        for direction in [Direction::Down, Direction::Up] {
            let has_seen_all = self.look_beyond(direction).await?.end.is_some();
            if let Some(item) = self.bring_back(name).await? {
                return Ok(Some(Sought::Here(item)));
            }
            if !has_seen_all {
                return Ok(None);
            }
        }
        let out = Screen { items: self.out.clone(), ..Screen::default() };
        if let Found::Several(items) = screen::find_to_press(name, &out) {
            let names: Vec<String> = items.iter().take(6).map(|item| format!("\"{}\"", item.label)).collect();
            return missing(format!("several things fit, none of them on the screen: {}. Read them with read down 5 or read up 5, and then use the number", names.join(", ")));
        }
        // whether more comes at its end is seen only there: to go there and back took 3 of 4.6 s, and of 737 names on the phone it found none (2026-12-31)
        Ok(Some(Sought::NotLoaded))
    }

    async fn search_further_down(&mut self, name: &str) -> Result<Descent, Stop> {
        let start = Instant::now();
        let mut pages = 0;
        while pages < MOST_PAGES && start.elapsed() < LONGEST_SEARCH {
            if !self.scroll(Direction::Down, pages == 0).await? {
                return Ok(Descent { found: None, pages, has_ended: true });
            }
            pages += 1;
            if let Some(item) = self.appears(name, Duration::ZERO).await? {
                return Ok(Descent { found: Some(item), pages, has_ended: false });
            }
        }
        Ok(Descent { found: None, pages, has_ended: false })
    }

    /// iOS scrolls to the top when the status bar is touched.
    pub(super) async fn scroll_to_top(&mut self) -> Result<(), Stop> {
        let of_the_page = |screen: &Screen| screen.items.iter().filter(|item| item.is_web).map(|item| (item.object, item.frame)).collect::<Vec<_>>();
        let mut has_moved = self.is_brought_to_the_top().await?;
        // the first touch may only have made the bars of a browser large again
        for _ in 0..if guard::is_browser(&self.now.bundle_id) { 2 } else { 1 } {
            if !has_moved {
                let before = of_the_page(&self.now);
                self.phone.touch(Spot { x: 0.25, y: 0.012 }, Duration::ZERO).await?;
                self.stir(QUIET_SCROLL).await?;
                has_moved = of_the_page(&self.now) != before;
            }
        }
        self.steps.push(Step::Top);
        Ok(())
    }

    /// A page of the web tells its first thing, and iOS brings it up. The touch above takes 0.5 to 4 s, and while the bars of Safari are small it only makes them large again: the page stayed where
    /// it was, and was looked at five times over (an exam in a simulator, 2026-12-31).
    async fn is_brought_to_the_top(&mut self) -> Result<bool, Stop> {
        if !self.now.items.iter().any(|item| item.is_web) {
            return Ok(false);
        }
        let Some(first) = self.look_beyond(Direction::Up).await?.end else { return Ok(false) };
        Ok(self.now.items.iter().any(|item| item.object == first) || self.bring(first).await?)
    }

    pub(super) fn spot(&self, item: &Item) -> Spot {
        let (x, y) = item.frame.center();
        Spot { x: x / self.now.frame.width, y: y / self.now.frame.height }
    }

    /// The field to write into, once there is one.
    pub(super) async fn field(&mut self) -> Result<Item, Stop> {
        let start = Instant::now();
        loop {
            let fields = || self.now.items.iter().filter(|item| item.role.takes_text());
            if let Some(item) = fields().find(|item| item.is_focused).or_else(|| fields().find(|item| item.role == Role::Search)).or_else(|| fields().next()) {
                return Ok(item.clone());
            }
            if start.elapsed() > ARRIVAL {
                return refuse("there is no field to write into");
            }
            self.now = self.glance_on(ARRIVAL.saturating_sub(start.elapsed())).await?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::ObjectRef;

    /// An exam had a clock above its questions, and after every answer the next one waited 0.65 s, as if the page were sliding away (2026-12-30).
    #[test]
    fn a_clock_on_a_page_of_the_web_does_not_make_it_another_page() {
        let item = |id: u64, role: Role, is_web: bool| Item {
            object: ObjectRef { pid: 1, id, is_app: false }, role, label: format!("{id}"), value: String::new(), whole: None, is_selected: false, is_enabled: true, is_focused: false, is_web, control: None, frame: crate::ax::Rect::default(),
        };
        let page = |items: &[Item]| Screen { items: items.to_vec(), ..Screen::default() };
        let (bar, answer, clock) = (item(1, Role::Button, false), item(2, Role::Switch, true), item(3, Role::Text, true));
        let before = page(&[bar.clone(), answer.clone(), clock]);
        let is_in_place = |now: &[Item]| stays_in_place(&before, &page(now));
        assert!(is_in_place(&before.items) && is_in_place(&[bar.clone(), answer.clone(), item(4, Role::Text, true), item(5, Role::Text, true)]));
        // what came below an answer comes of a choice only if one was made, and not where what can be pressed has made way for something else
        let marked = Item { is_selected: true, ..answer.clone() };
        let ticked = Item { value: "1".into(), ..answer.clone() };
        assert!([&marked, &ticked].into_iter().all(|chosen| was_chosen(&before, &page(&[bar.clone(), chosen.clone(), item(4, Role::Text, true)]))));
        assert!(!was_chosen(&before, &page(&[before.items.clone(), vec![item(4, Role::Text, true)]].concat())));
        assert!(!was_chosen(&before, &page(&[bar.clone(), Item { object: ObjectRef { pid: 1, id: 9, is_app: false }, ..marked.clone() }])));
        assert!(!was_chosen(&before, &page(&[bar.clone(), marked, item(6, Role::Button, false)])));
        // an answer that has gone, and a page of an app that comes over this one
        assert!(!is_in_place(&[bar.clone(), item(4, Role::Text, true)]));
        assert!(!is_in_place(&[before.items.clone(), vec![item(6, Role::Button, false)]].concat()));
        // where an app writes something anew nobody knows whether its page is just leaving
        let old = page(&[bar.clone(), item(7, Role::Text, false)]);
        assert!(!stays_in_place(&old, &page(&[bar, item(8, Role::Text, false)])));
    }
}
