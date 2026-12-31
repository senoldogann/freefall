//! Pages that a test writes down as text, for whoever needs more of the simulated phone than its own few apps:
//!
//! ```text
//! == net.whatsapp.WhatsApp WhatsApp        an app, its id and its name
//! # sohbetler                              a page; the first one is where the app begins
//! # tarif at daddr= keys                   a link with this in it leads there; a keyboard covers its lower half while something is written
//! # results                                what the search field of the app leads to
//! title Sohbetler                          what stands on it: the kind, the name, " = " and the value, " -> " and what a press does
//! ~button Ali, Selam -> ali                on the page of results only if it was looked for
//! [reklam, >2] *button Kapat -> -reklam    only with this flag and after two seconds; the star: it is selected
//! key Gönder -> !gitti                     the Return key of a page with keys, which has no keyboard before this one is there; without such a line it says "Bitti"
//! ```
//!
//! What a press does, one after another between ";": the name of a page, `back`, `=page` in place of this one, `later 200 page` when it comes
//! only after so many milliseconds, `+flag`, `-flag`, `!fact` that happened, `say text` that stands there from then on, `set name = value` on whichever page, `pick` to select it, `clear` to
//! empty the fields. The flag `keys` holds while something is written. `{Name}` is what stands in that field, or what a wheel was turned to. A flag can be the name of a field that has something in it, and `none` means
//! that nothing was found. `{every 1000}` in a name is a clock that runs since the page was opened and shows something else every so many milliseconds;
//! `{count 1000}` is a number that does the same.

use std::collections::HashMap;

use freefall::ax::{Data, traits};
use freefall::core::words::fold;

use super::{Does, Row, State};

#[derive(Debug, Clone, Default)]
pub struct Scene {
    /// By the id of the app: its name and its first page.
    apps: HashMap<String, (String, String)>,
    pages: HashMap<String, Page>,
}

#[derive(Debug, Clone, Default)]
struct Page {
    app: String,
    link: Option<String>,
    has_keys: bool,
    lines: Vec<Line>,
}

#[derive(Debug, Clone)]
struct Line {
    when: Vec<String>,
    is_result: bool,
    is_picked: bool,
    kind: String,
    label: String,
    value: String,
    script: String,
}

/// The page to which searching in an app leads.
fn results(app: &str) -> String {
    format!("results {app}")
}

impl Scene {
    pub fn read(text: &str) -> Self {
        let mut scene = Self::default();
        let (mut app, mut page) = (String::new(), String::new());
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if let Some(rest) = line.strip_prefix("== ") {
                let (id, name) = rest.split_once(' ').expect("an app has an id and a name");
                app = id.to_owned();
                scene.apps.insert(app.clone(), (name.to_owned(), String::new()));
            } else if let Some(rest) = line.strip_prefix("# ") {
                let (rest, has_keys) = rest.strip_suffix(" keys").map_or((rest, false), |rest| (rest, true));
                let (name, link) = rest.split_once(" at ").map_or((rest, None), |(name, link)| (name, Some(link.to_owned())));
                page = if name == "results" { results(&app) } else { name.to_owned() };
                let first = &mut scene.apps.get_mut(&app).expect("a page belongs to an app").1;
                if first.is_empty() {
                    first.clone_from(&page);
                }
                assert!(scene.pages.insert(page.clone(), Page { app: app.clone(), link, has_keys, lines: Vec::new() }).is_none(), "two pages {page}");
            } else {
                scene.pages.get_mut(&page).expect("a line belongs to a page").lines.push(Line::read(line));
            }
        }
        scene
    }

    /// All apps in it, with their names.
    pub fn apps(&self) -> impl Iterator<Item = (&str, &str)> {
        self.apps.iter().map(|(id, (name, _))| (id.as_str(), name.as_str()))
    }

    pub fn has_page(&self, name: &str) -> bool {
        self.pages.contains_key(name)
    }

    /// Lines that lead to a page that is not there, or are of no kind there is.
    pub fn dead_ends(&self) -> Vec<String> {
        const KINDS: [&str; 20] = ["key", "title", "text", "button", "back", "off", "link", "tab", "field", "password", "webfield", "webpassword", "webtitle", "webtext", "webbutton", "search", "switch", "wheel", "image", "spinner"];
        let is_known = |step: &str| {
            let is_later = step.strip_prefix("later ").and_then(|rest| rest.split_once(' ')).is_some_and(|(ms, page)| ms.parse::<u64>().is_ok() && self.has_page(page));
            is_later || step.is_empty() || step.starts_with(['!', '+', '-']) || step.starts_with("say ") || step.starts_with("set ") || ["back", "clear", "unfocus", "pick", "turn"].contains(&step) || self.has_page(step.trim_start_matches('='))
        };
        let lines = self.pages.iter().flat_map(|(name, page)| page.lines.iter().map(move |line| (name, line)));
        lines.flat_map(|(name, line)| {
            let kind = (!KINDS.contains(&line.kind.as_str())).then(|| format!("page {name}: nothing is called {}", line.kind));
            kind.into_iter().chain(line.script.split(';').map(str::trim).filter(|step| !is_known(step)).map(move |step| format!("page {name}, {}: there is no page {step}", line.label)))
        }).collect()
    }

    pub(super) fn first(&self, app: &str) -> Option<&str> {
        self.apps.get(app).map(|(_, first)| first.as_str())
    }

    pub(super) fn name(&self, app: &str) -> Option<&str> {
        self.apps.get(app).map(|(name, _)| name.as_str())
    }

    /// Where a link leads, and what is looked for there. The page that says most about it is meant.
    pub(super) fn behind(&self, app: &str, link: &str) -> Option<(String, String)> {
        let link = freefall::core::links::readable(link);
        let known = self.pages.iter().filter(|(_, page)| page.app == app).filter_map(|(name, page)| page.link.as_ref().filter(|part| link.contains(*part)).map(|part| (name, part.len())));
        if let Some((name, _)) = known.max_by_key(|(_, length)| *length) {
            return Some((name.clone(), String::new()));
        }
        let words = ["search?q=", "search_query=", "spotify:search:", "maps://?q=", "&term="].iter().find_map(|start| link.split_once(start)).map(|(_, words)| words.to_owned())?;
        self.pages.contains_key(&results(app)).then(|| (results(app), words))
    }
}

impl Line {
    fn read(line: &str) -> Self {
        let (when, rest) = line.strip_prefix('[').and_then(|line| line.split_once("] ")).unwrap_or(("", line));
        let (is_result, rest) = rest.strip_prefix('~').map_or((false, rest), |rest| (true, rest));
        let (is_picked, rest) = rest.strip_prefix('*').map_or((false, rest), |rest| (true, rest));
        let (rest, script) = rest.split_once(" ->").unwrap_or((rest, ""));
        let (kind, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let (label, value) = rest.split_once(" = ").unwrap_or((rest, ""));
        let when = when.split(',').map(str::trim).filter(|when| !when.is_empty()).map(str::to_owned).collect();
        Self { when, is_result, is_picked, kind: kind.to_owned(), label: label.trim().to_owned(), value: value.trim().to_owned(), script: script.trim().to_owned() }
    }
}

/// The numbers and traits by which iOS tells one kind from another.
fn nature(kind: &str) -> (i64, u64) {
    match kind {
        "title" => (48, traits::HEADER),
        "text" => (48, traits::TEXT),
        "button" => (9, traits::BUTTON),
        "back" => (9, traits::BUTTON | traits::BACK_BUTTON),
        "off" => (9, traits::BUTTON | traits::DISABLED),
        "link" => (42, traits::LINK),
        "tab" => (80, traits::TAB),
        "field" => (49, traits::TEXT_FIELD),
        "password" => (50, traits::TEXT_FIELD),
        "webfield" => (49, traits::TEXT_FIELD | traits::WEB),
        "webpassword" => (50, traits::TEXT_FIELD | traits::WEB),
        "webtitle" => (48, traits::HEADER | traits::WEB),
        "webtext" => (48, traits::TEXT | traits::WEB),
        "webbutton" => (9, traits::BUTTON | traits::WEB),
        "search" => (45, traits::SEARCH_FIELD),
        "switch" => (40, traits::SWITCH),
        "wheel" => (48, traits::ADJUSTABLE),
        "image" => (43, traits::IMAGE),
        "spinner" => (36, 0),
        "key" => (20, traits::BUTTON),
        other => panic!("nothing is called {other}"),
    }
}

/// Every word that was looked for stands in the name of what is found, or begins one of its words.
fn is_found(words: &str, label: &str) -> bool {
    let label = fold(label);
    !words.trim().is_empty() && fold(words).split_whitespace().all(|word| label.contains(&format!(" {word}")))
}

/// What the return key says, and from where on the keyboard covers the page.
const RETURN: &str = "Bitti";
const TOP_OF_KEYS: f64 = 420.0;

/// Where a part of the keyboard is, if this is one, and how iOS calls it itself.
pub(super) fn key(row: &Row) -> Option<(&'static str, Data)> {
    match row.kind {
        19 => Some(("keyboard", Data::Rect(0.0, TOP_OF_KEYS, 440.0, 956.0 - TOP_OF_KEYS))),
        20 => Some(("done", Data::Rect(330.0, 890.0, 100.0, 45.0))),
        _ => None,
    }
}

impl State {
    /// A name as it reads just now. The row stays the same one while its clock runs.
    pub(super) fn running_on(&self, label: &str) -> String {
        let clock = label.split_once('{').and_then(|(before, rest)| {
            let (inside, after) = rest.split_once('}')?;
            let (what, every) = inside.split_once(' ')?;
            Some((before, what, every, after))
        });
        let Some((before, what, every, after)) = clock else { return label.to_owned() };
        let every: u128 = every.parse().expect("milliseconds");
        let steps = self.arrived.map_or(0, |arrived| arrived.elapsed().as_millis()) / every;
        let (seconds, hundredths) = (steps * every / 1000, steps * every / 10 % 100);
        let shown = match what {
            "count" => steps.to_string(),
            _ if every < 1000 => format!("{:02}:{:02},{hundredths:02}", seconds / 60, seconds % 60),
            _ => format!("{:02}:{:02}", seconds / 60, seconds % 60),
        };
        format!("{before}{shown}{after}")
    }

    fn has(&self, page: &str, flag: &str) -> bool {
        (flag == "keys" && self.focused.is_some()) || self.flags.contains(flag) || self.drafts.get(&(page.to_owned(), flag.to_owned())).is_some_and(|draft| !draft.is_empty())
    }

    /// What stands on a page of the scene. `None`: it is none of it.
    pub(super) fn staged(&self, name: &str) -> Option<Vec<Row>> {
        let page = self.scene.pages.get(name)?;
        let since = self.arrived.map_or(f64::MAX, |arrived| arrived.elapsed().as_secs_f64());
        let is_nothing_found = !page.lines.iter().any(|line| line.is_result && is_found(&self.query, &line.label));
        let holds = |when: &String| {
            let seconds = |text: &str| text.parse::<f64>().expect("seconds");
            match when.as_bytes()[0] {
                b'!' => !self.has(name, &when[1..]),
                b'>' => since >= seconds(&when[1..]),
                b'<' => since < seconds(&when[1..]),
                _ => if when == "none" { is_nothing_found } else { self.has(name, when) },
            }
        };
        let mut rows: Vec<Row> = Vec::new();
        for line in page.lines.iter().filter(|line| line.when.iter().all(holds) && (!line.is_result || is_found(&self.query, &line.label))) {
            let (kind, nature) = nature(&line.kind);
            let place = (name.to_owned(), line.label.clone());
            let is_picked = self.picked.get(name).map_or(line.is_picked, |picked| *picked == line.label);
            let value = match line.kind.as_str() {
                "search" => self.query.clone(),
                _ => self.drafts.get(&place).or_else(|| self.turned.get(&line.label)).cloned().unwrap_or_else(|| line.value.replace("\\n", "\n")),
            };
            let does = match line.kind.as_str() {
                "field" | "search" | "password" | "webfield" | "webpassword" => Does::Writes,
                "switch" => Does::Script("turn".into()),
                "back" => Does::Back,
                _ if line.script.is_empty() => Does::Nothing,
                _ => Does::Script(line.script.clone()),
            };
            let twin = rows.iter().filter(|row| row.kind == kind && row.label == line.label).count();
            rows.push(Row { kind, traits: nature | if is_picked { traits::SELECTED } else { 0 }, label: line.label.clone(), value, does, bar: None, twin });
        }
        rows.extend(self.said_there.get(name).into_iter().flatten().enumerate().map(|(index, said)| Row { twin: index + 100, ..super::text(said) }));
        if !page.has_keys || self.focused.is_none() {
            rows.retain(|row| row.kind != 20);
        } else if !page.lines.iter().any(|line| line.kind == "key") {
            rows.push(Row { kind: 20, ..super::button(RETURN, Does::Script("unfocus".into())) });
        }
        if rows.iter().any(|row| row.kind == 20) {
            rows.push(Row { kind: 19, ..super::button("", Does::Nothing) });
        }
        Some(rows)
    }

    /// Does what a line says, one thing after another.
    pub(super) fn follow(&mut self, script: &str, label: &str) {
        let page = self.page();
        let filled = script.split('{').enumerate().map(|(index, part)| match part.split_once('}') {
            Some((field, rest)) if index > 0 => self.drafts.get(&(page.clone(), field.to_owned())).or_else(|| self.turned.get(field)).cloned().unwrap_or_default() + rest,
            _ => part.to_owned(),
        });
        for step in filled.collect::<String>().split(';').map(str::trim) {
            if let Some(fact) = step.strip_prefix('!') {
                self.facts.push(fact.to_owned());
            } else if let Some(flag) = step.strip_prefix('+') {
                self.flags.insert(flag.to_owned());
            } else if let Some(flag) = step.strip_prefix('-') {
                self.flags.remove(flag);
            } else if let Some(other) = step.strip_prefix('=') {
                if !self.leave() {
                    self.pages.remove(&self.front);
                }
                let is_first = !self.pages.contains_key(&self.front);
                self.go(other);
                if is_first && let Some(pages) = self.pages.get_mut(&self.front) {
                    pages.remove(0);
                }
            } else if let Some(said) = step.strip_prefix("say ") {
                self.said_there.entry(page.clone()).or_default().push(said.to_owned());
            } else if let Some((name, value)) = step.strip_prefix("set ").and_then(|step| step.split_once(" = ")) {
                self.turned.insert(name.to_owned(), value.to_owned());
            } else if let Some((ms, page)) = step.strip_prefix("later ").and_then(|step| step.split_once(' ')) {
                self.go_later(ms.parse().expect("milliseconds"), page);
            } else {
                match step {
                    "back" => drop(self.leave()),
                    "clear" => self.drafts.retain(|(other, _), _| *other != page),
                    "unfocus" => self.focused = None,
                    "pick" => drop(self.picked.insert(page.clone(), label.to_owned())),
                    "turn" => self.turn(&page, label),
                    other => {
                        assert!(self.scene.pages.contains_key(other), "there is no page {other}");
                        self.go(other);
                    }
                }
            }
        }
    }

    fn turn(&mut self, page: &str, label: &str) {
        let is_on = self.staged(page).into_iter().flatten().any(|row| row.label == label && row.value == "1");
        let value = if is_on { "0" } else { "1" };
        self.facts.push(format!("anahtar {label}: {value}"));
        self.turned.insert(label.to_owned(), value.into());
    }

    /// Moves a wheel by one, all the way round from 59 to 0.
    pub(super) fn roll(&mut self, row: &Row, by: i64) -> bool {
        let Some(now) = row.value.split_whitespace().next().and_then(|number| number.parse::<i64>().ok()) else { return false };
        self.turned.insert(row.label.clone(), format!("{} dakika", (now + by).rem_euclid(60)));
        true
    }

    /// Takes what is written into a field of the scene. False if this page is none of it.
    pub(super) fn take_down(&mut self, field: &str, text: &str) -> bool {
        let page = self.page();
        let Some(line) = self.scene.pages.get(&page).and_then(|page| page.lines.iter().find(|line| line.label == field && ["field", "search"].contains(&line.kind.as_str()))).cloned() else { return false };
        if line.kind == "search" {
            let found = results(&self.front);
            if page != found && self.scene.pages.contains_key(&found) {
                self.go(&found);
                self.focused = Some(field.to_owned());
            }
            self.query = text.to_owned();
            return true;
        }
        self.drafts.insert((page, field.to_owned()), text.to_owned());
        if !line.script.is_empty() {
            self.follow(&line.script, field);
        }
        true
    }
}
