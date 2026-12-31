//! Looking at a page until it has changed or come to rest.
//!
//! Next to the phone every look is cheap, and whoever waits looks again and again. Over mobile data each look is a round trip, so there the
//! phone does the waiting and answers once (`crate::alone`).

use std::collections::HashSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::info;

use crate::ax::{self, Act, AxError, ObjectRef, Stop, Told, Translator, Untold};
use crate::core::action::Direction;
use crate::core::numbers::Noted;
use crate::core::screen::{self, Item, Screen};
use crate::phone::{Moved, PhoneError, Spot};
use crate::ports::Device;

/// What a look waits for, and no longer than that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Not,
    /// Something else is to be read than on the page from before.
    ForChange(Duration),
    /// Two looks in a row read much the same, and nothing is loading.
    ForRest(Duration),
    /// The same for whoever has read the page a moment ago: that was the first of the two looks.
    ForRestSince(Duration),
}

/// The same on its way to the phone, which has not kept the page from before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "until", rename_all = "snake_case")]
pub enum Until {
    Now,
    Change { unlike: u64, ms: u64 },
    /// `like` is the page of the look before this one, if that counts. An app from before 2026-12-29 looks twice all the same.
    Rest { ms: u64, #[serde(default, skip_serializing_if = "Option::is_none")] like: Option<u64> },
}

impl Until {
    pub fn of(wait: Wait, last: &Screen) -> Self {
        let ms = |time: Duration| u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        match wait {
            Wait::Not => Self::Now,
            Wait::ForChange(time) => Self::Change { unlike: digest(last), ms: ms(time) },
            Wait::ForRest(time) => Self::Rest { ms: ms(time), like: None },
            Wait::ForRestSince(time) => Self::Rest { ms: ms(time), like: Some(digest(last)) },
        }
    }
}

pub struct Looked {
    pub screen: Screen,
    /// It was seen to hold still. If not, that is not known.
    pub is_still: bool,
}

/// The same number for pages that read the same (`screen::reads_the_same`), on the Mac and on the phone.
fn digest(screen: &Screen) -> u64 {
    // FNV-1a: what the standard library hashes with may be another thing in another build
    let mut number = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |text: &str| {
        for byte in text.bytes().chain([0xff]) {
            number = (number ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    add(&screen.app);
    add(if screen.return_key.is_some() { "keyboard" } else { "" });
    for item in &screen.items {
        add(item.role.name());
        add(&item.text());
        add(if item.is_selected { "selected" } else { "" });
        add(if item.is_enabled { "" } else { "disabled" });
    }
    number
}

/// Looks until that is so. An app that is just starting has nothing to show yet, which is waited for as well.
pub async fn look_until(phone: &impl Device, owner: &str, last: &Screen, until: &Until) -> Result<Looked, AxError> {
    let start = Instant::now();
    let is_over = |ms: u64| start.elapsed() >= Duration::from_millis(ms);
    let mut before: Option<Screen> = None;
    loop {
        let screen = match phone.read_front(owner, before.as_ref().unwrap_or(last)).await {
            Err(AxError::Refused { .. }) if matches!(until, Until::Change { ms, .. } | Until::Rest { ms, .. } if !is_over(*ms)) => {
                tokio::time::sleep(Duration::from_millis(20)).await;
                continue;
            }
            screen => screen?,
        };
        let reads_like_before = match (&before, until) {
            (Some(before), _) => screen::reads_much_the_same(&screen, before),
            (None, Until::Rest { like: Some(like), .. }) => digest(&screen) == *like,
            (None, _) => false,
        };
        let is_still = reads_like_before && !screen.is_loading && !screen.items.is_empty();
        let is_done = match until {
            Until::Now => true,
            Until::Change { unlike, ms } => digest(&screen) != *unlike || is_over(*ms),
            Until::Rest { ms, .. } => is_still || is_over(*ms),
        };
        if is_done {
            return Ok(Looked { screen, is_still });
        }
        before = Some(screen);
    }
}

/// Waits until an app that was opened is in front. An app that is just leaving must not be read: iOS puts it to sleep in
/// the middle of an answer, and everybody behind it waits ten seconds (seen on the phone 2026-12-25).
pub async fn arrive(phone: &impl Device, process: i64, limit: Duration) -> bool {
    let start = Instant::now();
    let is_there = async || ax::front_app(phone.eyes()).await.is_ok_and(|app| app.pid == process);
    loop {
        if is_there().await {
            return true;
        }
        if start.elapsed() >= limit {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The same for whoever goes on in that app.
pub async fn wait_for_front(phone: &impl Device, process: i64) -> Result<(), PhoneError> {
    if arrive(phone, process, Duration::from_secs(5)).await { Ok(()) } else { came(phone.eyes(), process).await }
}

/// What became of an app that was opened, once nobody waits for it any more. If something else is known to be in front, whoever opened it has to
/// look at that first: a link may have handed over to another app, or iOS asks something. If nobody can say, it counts as open.
pub async fn came(eyes: &impl Translator, process: i64) -> Result<(), PhoneError> {
    match ax::front_app(eyes).await {
        Ok(app) if app.pid != process => Err(PhoneError::NotInFront),
        _ => Ok(()),
    }
}

/// A wheel that is not there after this long is told where it stands. On the phone a step takes some hundredths of a second, and the Mac waits
/// 20 s for an answer.
const LONGEST_TURN: Duration = Duration::from_secs(15);
const MOST_STEPS: usize = 75;

/// Which way a wheel is turned first.
pub fn toward(from: &str, wanted: &str) -> Act {
    let number = |text: &str| text.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect::<String>().parse::<i64>().ok();
    match (number(wanted), number(from)) {
        (Some(wanted), Some(now)) if wanted < now => Act::Decrement,
        _ => Act::Increment,
    }
}

/// Turns a wheel, slider or stepper step by step until it shows the value or goes on neither way, and returns what it shows then.
pub async fn turn(eyes: &impl Translator, object: ObjectRef, from: &str, wanted: &str) -> Result<String, AxError> {
    let start = Instant::now();
    let mut act = toward(from, wanted);
    let mut last = from.to_owned();
    let mut has_turned_back = false;
    for _ in 0..MOST_STEPS {
        ax::act(eyes, object, act).await?;
        let now = ax::look_at(eyes, object).await?.value;
        if screen::has_reached(&now, wanted) || start.elapsed() > LONGEST_TURN {
            return Ok(now);
        }
        if now == last {
            if has_turned_back {
                break;
            }
            has_turned_back = true;
            act = if act == Act::Increment { Act::Decrement } else { Act::Increment };
        }
        last = now;
    }
    Ok(last)
}

/// What stood on the pages that somebody went through.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pages {
    /// Line by line, from top to bottom, what was not on the page before.
    pub found: Vec<String>,
    /// The page at which it ended.
    pub now: Screen,
    /// There was nothing more in that direction.
    pub is_all: bool,
    /// A page went on by more than a screen, so lines between two readings may have been skipped unseen.
    pub has_gap: bool,
    /// What can be pressed on the pages before the last one. The phone still knows it.
    pub left: Vec<Item>,
    /// The last thing of a page that was read to its end and not gone to: some have more for whoever comes there.
    pub end: Option<ObjectRef>,
    /// The page at which it ended was seen to hold still, and nothing went wrong after that. If not, that is not known.
    pub is_still: bool,
    /// What a page of the web keeps back. If these are its texts, nothing was read, and nothing of it moved.
    pub untold: Untold,
}

/// The longest wait for a page that was pushed on to change, and to come to rest.
const PUSHED: Duration = Duration::from_millis(300);
const COMES_TO_REST: Duration = Duration::from_millis(1800);
/// So long a page has to have stood still since it was first seen elsewhere. Two looks take the phone itself that long, 61 ms each at the least
/// (research_notes/2026-12-27-phone-brain-design.md), and over a line one look does.
const STOOD_STILL: Duration = Duration::from_millis(120);

/// Looks until the page that was moved away from `from` holds still. `seen` is the look that saw it move, and the first of the two that have to agree. That is enough only if nothing
/// has slid in between and if they are far enough apart: otherwise there is one look more, as after every push until 2026-12-31.
async fn come_to_rest(phone: &impl Device, owner: &str, from: &Screen, seen: Screen) -> Result<Looked, AxError> {
    let start = Instant::now();
    let looked = look_until(phone, owner, &seen, &Until::of(Wait::ForRestSince(COMES_TO_REST), &seen)).await?;
    let is_as_seen = looked.is_still && screen::reads_the_same(&looked.screen, &seen);
    let is_sure = start.elapsed() >= STOOD_STILL && screen::stands_the_same(&looked.screen, &seen) && !screen::reads_the_same(&seen, from);
    if !is_as_seen || is_sure {
        return Ok(looked);
    }
    let left = COMES_TO_REST.saturating_sub(start.elapsed());
    look_until(phone, owner, &looked.screen, &Until::of(Wait::ForRestSince(left), &looked.screen)).await
}

/// Goes on from the page `now`, page by page, until there is nothing more or `most` letters are read. A page of the web is read at once.
///
/// `end` is the last thing of a page that was read to its end already. With no `pages` at all only a page of the web is read, and nothing on the screen moves.
pub async fn read_on<D: Device>(phone: &mut D, owner: &str, now: Screen, direction: Direction, pages: usize, most: usize, end: Option<ObjectRef>) -> Result<Pages, PhoneError> {
    if now.items.iter().any(|item| item.is_web) {
        match read_web(phone, owner, &now, direction, pages, most, end).await {
            Ok(Some(read)) => return Ok(read),
            Ok(None) => {}
            Err(error) => {
                info!(%error, "the page was not read at once");
                // of one with more than ten thousand things no answer came within 5.7 s, and whoever waits as long for one has no reader any more (on the phone, 2026-12-31)
                if matches!(error, PhoneError::Ax(AxError::Closed | AxError::Timeout(_))) {
                    phone.reopen_eyes().await?;
                }
            }
        }
    }
    let mut read = Pages { now, ..Pages::default() };
    for _ in 0..pages {
        let Pushed { page: Looked { screen: next, is_still }, by_finger, has_moved } = match push(phone, owner, &read.now, direction).await {
            Ok(pushed) => pushed,
            // what was read until then is worth something, and whoever goes on finds out what is wrong
            Err(_) if !read.found.is_empty() => {
                read.is_still = false;
                return Ok(read);
            }
            Err(error) => return Err(error),
        };
        read.is_still = is_still;
        if !has_moved {
            read.is_all = true;
            return Ok(read);
        }
        let next = with_numbers(next, &read.now.numbers);
        let (came, overlaps) = screen::came(&read.now, &next);
        // a list that is asked goes on by a page and leaves nothing out, also where no line is on both
        read.has_gap |= by_finger && !overlaps && !came.is_empty();
        read.is_all = came.is_empty();
        let found = std::mem::take(&mut read.found);
        read.found = if direction == Direction::Down { [found, came].concat() } else { [came, found].concat() };
        read.left = screen::out_of_sight(&read.left, &read.now, &next);
        read.now = next;
        if read.is_all || read.found.iter().map(String::len).sum::<usize>() > most {
            break;
        }
    }
    Ok(read)
}

/// So often a page of the web that gets longer at its end is followed at once.
const MOST_ROUNDS: usize = 5;

/// What stands below the screen on a page of the web, or above it, read where it lies. The usual reading is told of nothing but what can be seen, so a long page had to be pushed on
/// screen by screen: 8 s for five of them on the phone (2026-12-30). What was read to its end stays where it is, and `end` says up to where: to go there and see whether more comes
/// took 1.5 of the 2.5 s of each reading, and of most pages that is all there is (2026-12-31). Whoever asks again from that `end` is shown what comes there. `None` if there is no
/// such page.
async fn read_web<D: Device>(phone: &mut D, owner: &str, now: &Screen, direction: Direction, pages: usize, most: usize, end: Option<ObjectRef>) -> Result<Option<Pages>, PhoneError> {
    let begun = Instant::now();
    let ms = || begun.elapsed().as_millis() as u64;
    let root = ax::front_app(phone.eyes()).await?;
    let mut now = now.clone();
    let (mut web, mut others) = page_in_sight(phone, root, &now, direction).await?;
    // Safari shows a page that was open already, and has loaded it anew 0.3 to 0.8 s later: it says the same then, and nothing of what was seen is there any more (2026-12-31)
    if web.is_none() && others.iter().flatten().any(|things| *things > 0) {
        now = phone.read_front(owner, &now).await?;
        (web, others) = page_in_sight(phone, root, &now, direction).await?;
    }
    let Some((web, Told { mut stops, untold })) = web else {
        info!(things = ?others, seen = now.items.iter().filter(|item| item.is_web).count(), ms = ms(), "none of the pages is the one on the screen");
        return Ok(None);
    };
    // for whoever only looks for a name it is still worth something
    if untold == Untold::Texts && pages > 0 {
        info!(things = stops.len(), ms = ms(), "the page keeps its texts back");
        return Ok(Some(Pages { now, untold, ..Pages::default() }));
    }
    let is_all = untold != Untold::Texts;
    let is_seen = |object: &ObjectRef| now.items.iter().any(|item| item.object == *object);
    let place = |stops: &[Stop], object: ObjectRef| stops.iter().position(|stop| stop.object == object);
    let mut read = Pages { now: now.clone(), untold, ..Pages::default() };
    // what the bar of a browser lies over is not on the screen, and the lines below the bar are: up to the first gap all is known. An answer of an exam that lay there was "not on this
    // page" (on the phone, 2026-12-31)
    let first = stops.iter().position(|stop| is_seen(&stop.object)).unwrap_or_default();
    let gap = first + stops[first..].iter().take_while(|stop| is_seen(&stop.object)).count();
    // and whoever has seen the last thing of a page asks for what comes behind it
    let mut last = end.and_then(|end| place(&stops, end)).unwrap_or(gap.saturating_sub(1));
    let is_at_end = last + 1 == stops.len();
    if is_at_end && pages == 0 && is_all {
        read.end = Some(stops[last].object);
    }
    for _ in 0..if is_at_end { pages.min(MOST_ROUNDS) } else { 1 } {
        if is_at_end {
            let at = stops[last].object;
            read.now = with_numbers(go_to(phone, owner, &read.now, at).await?, &read.now.numbers);
            let Pushed { page, has_moved, .. } = push(phone, owner, &read.now, direction).await?;
            if has_moved {
                read.now = with_numbers(page.screen, &read.now.numbers);
            }
            let Some(Told { stops: grown, .. }) = way_of(phone, web, direction).await? else { break };
            let Some(still) = place(&grown, at) else { break };
            (stops, last) = (grown, still);
            if last + 1 == stops.len() {
                read.is_all = true;
                read.is_still = page.is_still;
                break;
            }
        }
        let found_ms = ms();
        let mut letters: usize = read.found.iter().map(String::len).sum();
        let to = last + stops[last + 1..].iter().take_while(|stop| {
            let has_room = letters <= most;
            letters += stop.letters;
            has_room
        }).count();
        // with what stands before it on the page, because what is written beside a number says whether it may be told
        let beside = if direction == Direction::Down { last.saturating_sub(BESIDE)..=to } else { last..=(to + BESIDE).min(stops.len() - 1) };
        let these = stops[beside].iter().cloned();
        let page = ax::read_these(phone.eyes(), root, if direction == Direction::Down { these.collect() } else { these.rev().collect() }).await?;
        let whole = crate::agent::shown(phone, page, owner);
        let new: HashSet<ObjectRef> = stops[last + 1..=to].iter().map(|stop| stop.object).filter(|object| !is_seen(object)).collect();
        let more: Vec<Item> = whole.items.into_iter().filter(|item| new.contains(&item.object)).collect();
        let read_ms = ms() - found_ms;
        let found = screen::lines(&Screen { items: more.clone(), ..Screen::default() });
        read.found = if direction == Direction::Down { [std::mem::take(&mut read.found), found].concat() } else { [found, std::mem::take(&mut read.found)].concat() };
        let has_room = to + 1 == stops.len();
        let next = if has_room || pages == 0 { read.now.clone() } else { go_to(phone, owner, &read.now, stops[to].object).await? };
        info!(things = stops.len(), read = to - last, letters, found_ms, read_ms, moved_ms = ms() - found_ms - read_ms, "read at once");
        read.left = screen::out_of_sight(&read.left, &Screen { items: [std::mem::take(&mut read.now.items), more].concat(), ..Screen::default() }, &next);
        read.now = with_numbers(with_numbers(next, &whole.numbers), &read.now.numbers);
        last = to;
        read.end = (has_room && is_all).then(|| stops[to].object);
        if !has_room {
            break;
        }
    }
    // the reading took a while, and here a look is no way over the line
    if pages > 0 && !read.is_all {
        read.is_still = phone.read_front(owner, &read.now).await.is_ok_and(|after| stands_still(&read.now, &after));
    }
    Ok((read.is_all || read.end.is_some() || !read.found.is_empty()).then_some(read))
}

/// A page of the web and the things on it.
type Web = (ObjectRef, Told);

/// The page of the web of which something stands on this screen, or how many things there are on each of the others.
async fn page_in_sight<D: Device>(phone: &mut D, root: ObjectRef, now: &Screen, direction: Direction) -> Result<(Option<Web>, Vec<Option<usize>>), PhoneError> {
    let mut others = Vec::new();
    for web in ax::webs(phone.eyes(), root).await? {
        match way_of(phone, web, direction).await? {
            Some(told) if told.stops.iter().any(|stop| now.items.iter().any(|item| item.object == stop.object)) => return Ok((Some((web, told)), others)),
            told => others.push(told.map(|told| told.stops.len())),
        }
    }
    Ok((None, others))
}

/// The things of a page in the order in which somebody comes by them who goes this way.
async fn way_of<D: Device>(phone: &mut D, web: ObjectRef, direction: Direction) -> Result<Option<Told>, PhoneError> {
    let mut told = ax::told_by(phone.eyes(), web).await?;
    if direction == Direction::Up && let Some(told) = &mut told {
        told.stops.reverse();
    }
    Ok(told)
}

/// With what is known of the numbers that stood on the pages before: they are read as much as those on this one.
fn with_numbers(mut screen: Screen, before: &[Noted]) -> Screen {
    let more: Vec<Noted> = before.iter().filter(|noted| !screen.numbers.contains(noted)).cloned().collect();
    screen.numbers.splice(0..0, more);
    screen
}

/// The screen with this thing of a page on it, once the page has come to rest.
async fn go_to<D: Device>(phone: &mut D, owner: &str, now: &Screen, object: ObjectRef) -> Result<Screen, PhoneError> {
    ax::act(phone.eyes(), object, Act::ScrollToVisible).await?;
    let seen = look_until(phone, owner, now, &Until::of(Wait::ForChange(PUSHED), now)).await?.screen;
    Ok(come_to_rest(phone, owner, now, seen).await?.screen)
}

/// So many things before the first new one are looked at with it.
const BESIDE: usize = 12;

/// Whether everything of the page is where it was when it was looked at before, and nothing more is on its way.
fn stands_still(before: &Screen, after: &Screen) -> bool {
    after.items == before.items && !after.items.is_empty() && !after.is_loading
}

/// What came of pushing a page on: the next one once it holds still, or after a while.
struct Pushed {
    page: Looked,
    by_finger: bool,
    /// If not, there is nothing more, and `page` is the same one. It is still if everything on it stands where it stood.
    has_moved: bool,
}

/// Reading is nearly half of a long request (27 of 66 s, 2026-12-31), so the log tells where the time of each push goes.
async fn push<D: Device>(phone: &mut D, owner: &str, now: &Screen, direction: Direction) -> Result<Pushed, PhoneError> {
    let begun = Instant::now();
    let ms = || begun.elapsed().as_millis() as u64;
    let unlike = Until::of(Wait::ForChange(PUSHED), now);
    let act = if direction == Direction::Down { Act::PageDown } else { Act::PageUp };
    let changed = |screen: &Screen| !screen::reads_the_same(screen, now);
    let pushed = match anchor(now) {
        // a list that has ended says so
        Some(anchor) => matches!(ax::act(phone.eyes(), anchor, act).await, Ok(true)),
        None => false,
    };
    let moved = if pushed { Some(look_until(phone, owner, now, &unlike).await?.screen).filter(changed) } else { None };
    let by_finger = moved.is_none();
    let seen = if let Some(seen) = moved { seen } else {
        // where the phone knows no list, a finger may still move the page
        let (start, end) = finger(now, direction);
        phone.slide(start, end).await?;
        let after = look_until(phone, owner, now, &unlike).await?.screen;
        if !changed(&after) {
            info!(lines = now.items.len(), pushed, end_ms = ms(), "nothing more in that direction");
            let is_still = stands_still(now, &after);
            return Ok(Pushed { page: Looked { screen: after, is_still }, by_finger, has_moved: false });
        }
        after
    };
    let moved_ms = ms();
    let page = come_to_rest(phone, owner, now, seen).await?;
    info!(lines = page.screen.items.len(), by_finger, moved_ms, rest_ms = ms() - moved_ms, "pushed on");
    Ok(Pushed { page, by_finger, has_moved: true })
}

/// What is pushed to move the page: it holds most of the screen, not the bar above or below it.
pub fn anchor(now: &Screen) -> Option<ObjectRef> {
    let middle = now.frame.height / 2.0;
    let from_middle = |item: &Item| (item.frame.center().1 - middle).abs();
    now.items.iter().min_by(|a, b| from_middle(a).total_cmp(&from_middle(b))).map(|item| item.object)
}

/// From where to where a finger moves the page: above an open keyboard, which would swallow it, and not on a field,
/// a switch or a slider, which it would move instead of the page.
pub fn finger(now: &Screen, direction: Direction) -> (Spot, Spot) {
    let lowest = 0.72_f64.min(above_keyboard(now));
    if direction == Direction::Down { stroke(now, lowest, (lowest - 0.42).max(0.15)) } else { stroke(now, 0.30, lowest) }
}

/// The same for whoever takes pictures of a page and asks nothing of its lines: as far as the bars above and below leave room, so that each picture still shows
/// the last lines of the one before.
pub fn long_finger(now: &Screen) -> (Spot, Spot) {
    let lowest = 0.78_f64.min(above_keyboard(now));
    stroke(now, lowest, (lowest - 0.62).max(0.15))
}

/// How far down a finger may begin.
fn above_keyboard(now: &Screen) -> f64 {
    now.keyboard_top.map_or(0.95, |top| (top / now.frame.height.max(1.0) - 0.05).clamp(0.35, 0.95))
}

fn stroke(now: &Screen, from: f64, to: f64) -> (Spot, Spot) {
    let height = now.frame.height.max(1.0);
    let is_in_the_way = |x: f64| {
        now.items.iter().any(|item| {
            matches!(item.role, screen::Role::Field | screen::Role::Password | screen::Role::Search | screen::Role::Switch | screen::Role::Slider | screen::Role::Wheel | screen::Role::Stepper)
                && (item.frame.x..item.frame.x + item.frame.width).contains(&(x * now.frame.width.max(1.0)))
                && (item.frame.y..item.frame.y + item.frame.height).contains(&(from * height))
        })
    };
    let x = [0.5, 0.85, 0.15].into_iter().find(|x| !is_in_the_way(*x)).unwrap_or(0.5);
    (Spot { x, y: from }, Spot { x, y: to })
}

/// Takes a picture with `shot` and moves the page on with `finger` as soon as iOS has made the picture, while it still comes and is made small: one after the
/// other that was 100 ms more for each picture of a document (on the phone, 2026-12-31). `shot` tells how many bytes the picture has once it is made.
///
/// At the end of a document the finger would push against the edge, and the page would have to come back first. There iOS makes the same picture again, so nobody moves after one
/// that is as long as the `last`. Without a picture the page is where it was.
pub async fn picture_ahead<T>(
    last: usize,
    (start, end): (Spot, Spot),
    shot: impl AsyncFnOnce(oneshot::Sender<usize>) -> Result<T, PhoneError>,
    mut finger: impl AsyncFnMut(Spot, Spot) -> Result<(), PhoneError>,
) -> Result<(T, Moved), PhoneError> {
    let (made, is_made) = oneshot::channel();
    let moving = async {
        match is_made.await {
            Ok(bytes) if !is_as_long(last, bytes) => Some(finger(start, end).await),
            _ => None,
        }
    };
    // both to their end: a finger that is dropped on its way stays on the page
    let (picture, moved) = tokio::join!(shot(made), moving);
    match picture {
        Ok(picture) => Ok((picture, moved)),
        Err(error) => {
            // nobody has seen this screen, so it must not be left behind
            if moved.is_some() {
                finger(end, start).await?;
            }
            Err(error)
        }
    }
}

/// Whether a picture may show the same as the one before, by their bytes alone. Rendered as an iPhone shows them, 2 of 17 and 1 of 15 screens of two PDFs were that close to the one before
/// them; with 2 % it were 3 and 4 (2026-12-31). What is taken for the same costs only the time that was to be won.
fn is_as_long(last: usize, bytes: usize) -> bool {
    last.abs_diff(bytes) * 100 < last
}

/// How a finger moves a page it reads: it slows down and rests before it lifts, because a page rolls on by about
/// half the speed at which the finger left it. The last steps are tiny and apart, which is what stops the roll;
/// resting alone does not. Each point with the wait after it; the whole takes about 298 ms. On a long page in Safari
/// (2026-12-27, iOS 27.2) the page kept lines of the one before 7 of 7 times, with a straight finger 2 of 7.
pub fn movement(start: Spot, end: Spot) -> Vec<(Spot, Duration)> {
    let at = |part: f64| Spot { x: start.x + (end.x - start.x) * part, y: start.y + (end.y - start.y) * part };
    // steady, then each step half the one before, so the speed only ever falls
    let main = (0..=21).map(|step| (at(0.88 * f64::from(step) / 21.0), Duration::from_millis(if step == 21 { 16 } else { 8 })));
    let tail = [(0.94, 16), (0.97, 16), (0.985, 16), (0.995, 16), (1.0, 50)].into_iter().map(|(part, ms)| (at(part), Duration::from_millis(ms)));
    main.chain(tail).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_that_reads_lifts_at_rest() {
        for (start, end) in [finger(&Screen::default(), Direction::Down), finger(&Screen::default(), Direction::Up), long_finger(&Screen::default())] {
            let points = movement(start, end);
            assert_eq!(points.first().map(|(spot, _)| *spot), Some(start));
            assert_eq!(points.last().map(|(spot, _)| *spot), Some(end));
            let total: Duration = points.iter().map(|(_, wait)| *wait).sum();
            assert!(total <= Duration::from_millis(370), "{total:?}");
            // it goes one way, the speed only ever falls, and the last step is slow enough that the page does not roll on
            let speeds: Vec<f64> = points.windows(2).map(|pair| (pair[0].0.y - pair[1].0.y) * (start.y - end.y).signum() / pair[0].1.as_secs_f64()).collect();
            assert!(speeds.iter().all(|speed| *speed >= 0.0) && speeds.windows(2).all(|pair| pair[1] <= pair[0] + 1e-9), "{speeds:?}");
            assert!(*speeds.last().expect("a last step") < 0.35);
        }
    }

    /// A picture of so many bytes that is made in 200 ms, comes in `comes` and is made small in 50, with a finger of 300. Returns how long both took, what came of them and where the
    /// finger went when.
    async fn ahead(last: usize, bytes: Option<usize>, comes: u64, end: Result<(), PhoneError>) -> (u128, Result<Option<bool>, PhoneError>, Vec<(u128, f64)>) {
        let (begun, ms) = (Instant::now(), |ms: u64| tokio::time::sleep(Duration::from_millis(ms)));
        let mut went = Vec::new();
        let shot = async |made: oneshot::Sender<usize>| {
            ms(200).await;
            if let Some(bytes) = bytes {
                let _ = made.send(bytes);
            }
            ms(comes).await;
            end?;
            ms(50).await;
            Ok(())
        };
        let finger = async |_: Spot, to: Spot| {
            went.push((begun.elapsed().as_millis(), to.y));
            ms(300).await;
            Ok(())
        };
        let came = picture_ahead(last, (Spot { x: 0.5, y: 0.78 }, Spot { x: 0.5, y: 0.16 }), shot, finger).await;
        (begun.elapsed().as_millis(), came.map(|((), moved)| moved.map(|moved| moved.is_ok())), went)
    }

    #[tokio::test(start_paused = true)]
    async fn the_finger_goes_while_the_picture_comes() {
        // 600 one after the other
        assert!(matches!(ahead(0, Some(900_000), 50, Ok(())).await, (500, Ok(Some(true)), went) if went == [(200, 0.16)]));
        // over a slow line the finger is not waited for
        assert!(matches!(ahead(700_000, Some(900_000), 600, Ok(())).await, (850, Ok(Some(true)), went) if went == [(200, 0.16)]));
        // as long as the last one: it may be the end, and whoever has seen it decides
        assert!(matches!(ahead(900_000, Some(900_400), 50, Ok(())).await, (300, Ok(None), went) if went.is_empty()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_screen_that_nobody_has_seen_is_not_left_behind() {
        let broken = || Err(PhoneError::Missing("camera"));
        // the line breaks while the picture comes: the finger lifts first, and then it takes the page back
        assert!(matches!(ahead(0, Some(900_000), 50, broken()).await, (800, Err(PhoneError::Missing("camera")), went) if went == [(200, 0.16), (500, 0.78)]));
        // no picture was made at all
        assert!(matches!(ahead(0, None, 50, broken()).await, (250, Err(PhoneError::Missing("camera")), went) if went.is_empty()));
    }

    #[test]
    fn a_picture_still_shows_the_last_lines_of_the_one_before() {
        let page = |keyboard_top: Option<f64>| Screen { frame: crate::ax::Rect { x: 0.0, y: 0.0, width: 440.0, height: 956.0 }, keyboard_top, ..Screen::default() };
        let far = |(start, end): (Spot, Spot)| start.y - end.y;
        // between the bars above and below there is room for 0.8 of the screen
        assert!((0.6..0.7).contains(&far(long_finger(&page(None)))) && far(finger(&page(None), Direction::Down)) < 0.45);
        // above a keyboard, which would swallow it
        let (start, end) = long_finger(&page(Some(600.0)));
        assert!(start.y * 956.0 < 600.0 && end.y >= 0.15 && end.y < start.y, "{start:?} {end:?}");
    }
}
