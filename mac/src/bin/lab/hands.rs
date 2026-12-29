//! What only a phone can tell about pressing, writing and waiting: each step is one row, as it is done now and as it could be.
//! `tools/hands.sh` makes a table of them. Everything happens in Ayarlar, where nothing is changed and only "deneme" is looked for.

use std::time::{Duration, Instant};

use freefall::ax::{self, Act, Element, Param, Request, Translator, traits};
use freefall::phone::{Phone, Spot};
use idevice::RsdService;
use idevice::core_device::ConfigurationServiceClient;
use idevice::core_device::hid::{KeyboardUsage, UniversalHidServiceClient};
use image::RgbaImage;

use super::{Came, Outcome, came, find, labels, ms, page};

const SETTINGS: &str = "com.apple.Preferences";
/// A page of Ayarlar that opens at once and changes nothing.
const PAGE: &str = "Genel";
/// Any search field.
const SEARCH: &str = "#45";
const WORD: &str = "deneme";
const TIMES: usize = 4;

type Settings = ConfigurationServiceClient<Box<dyn idevice::ReadWrite>>;

async fn settings(phone: &Phone) -> Outcome<Settings> {
    let (mut tunnel, mut services) = (phone.way().tunnel.clone(), phone.way().services.clone());
    Ok(ConfigurationServiceClient::connect_rsd(&mut tunnel, &mut services).await?)
}

pub async fn less_motion(phone: &Phone) -> Outcome<bool> {
    Ok(settings(phone).await?.get_reduce_motion().await?)
}

pub async fn move_less(phone: &Phone, is_on: bool) -> Outcome<()> {
    Ok(settings(phone).await?.set_reduce_motion(is_on).await?)
}

fn median(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(f64::NAN)
}

/// `name <tab> before <tab> after <tab> what else there is to know`
pub async fn row(phone: &mut Phone, what: &str) -> Outcome<String> {
    match what {
        "mark" => mark(phone).await,
        "press" => press(phone).await,
        "motion" => motion(phone).await,
        "still" => still(phone).await,
        "return" => keyboard_for_return(phone).await,
        "keyboard" => keyboard_arrives(phone).await,
        "write" => write(phone).await,
        other => Err(format!("no row {other}").into()),
    }
}

/// The first page of Ayarlar, from wherever it was left.
async fn first_page(phone: &mut Phone) -> Outcome<Vec<Element>> {
    phone.go_to(SETTINGS).await?;
    for _ in 0..6 {
        tokio::time::sleep(Duration::from_millis(700)).await;
        let now = page(phone, None).await?;
        let is_searching = now.iter().any(|element| element.kind == 45 && !element.value.is_empty());
        let closes = |element: &&Element| element.has(traits::BACK_BUTTON) || is_searching && ["kapat", "Kapat", "Vazgeç"].contains(&element.label.as_str());
        match now.iter().skip(1).find(closes) {
            Some(back) => drop(ax::act(phone.eyes(), back.object, Act::Press).await?),
            None => return Ok(now),
        }
    }
    Err("Ayarlar does not go back to its first page".into())
}

enum Hand {
    Accessibility,
    Finger,
}

/// Opens a page and goes back again. Returns how long it took until it had changed and until it held still.
async fn there_and_back(phone: &mut Phone, hand: &Hand, is_marked: bool) -> Outcome<Came> {
    let before = first_page(phone).await?;
    let target = find(&before, PAGE)?;
    let start = Instant::now();
    if is_marked {
        phone.mark(target.object);
    }
    match hand {
        Hand::Accessibility => drop(ax::act(phone.eyes(), target.object, Act::Press).await?),
        Hand::Finger => {
            let ((x, y), screen) = (target.frame.center(), before[0].frame);
            phone.touch(Spot { x: x / screen.width, y: y / screen.height }, Duration::ZERO).await?;
        }
    }
    came(phone, &before, start).await.ok_or_else(|| "the press did nothing".into())
}

async fn often(phone: &mut Phone, hand: Hand, is_marked: bool) -> Outcome<(f64, f64)> {
    let (mut changed, mut ready) = (Vec::new(), Vec::new());
    for _ in 0..TIMES {
        let came = there_and_back(phone, &hand, is_marked).await?;
        changed.push(came.changed);
        ready.push(came.ready);
    }
    Ok((median(changed), median(ready)))
}

async fn press(phone: &mut Phone) -> Outcome<String> {
    let ((by_access, _), (by_finger, _)) = (often(phone, Hand::Accessibility, false).await?, often(phone, Hand::Finger, false).await?);
    Ok(format!("a press until the page changes: accessibility, finger\t{by_access:.0}\t{by_finger:.0}\t"))
}

/// The setting comes back whatever happens here; if this program is ended, `tools/hands.sh` does it.
async fn motion(phone: &mut Phone) -> Outcome<String> {
    let was = less_motion(phone).await?;
    let measured = async {
        move_less(phone, false).await?;
        let moving = often(phone, Hand::Accessibility, false).await?;
        move_less(phone, true).await?;
        Outcome::Ok((moving, often(phone, Hand::Accessibility, false).await?))
    }
    .await;
    move_less(phone, was).await?;
    let ((changed, moving), (changed_too, still)) = measured?;
    Ok(format!("a press until the page is still: as it is, Reduce Motion\t{moving:.0}\t{still:.0}\tchanged after {changed:.0} and {changed_too:.0}"))
}

/// How much of the picture around this element is another one, in pixels.
fn differs(one: &RgbaImage, other: &RgbaImage, element: &Element, screen: f64) -> usize {
    let scale = f64::from(one.width()) / screen;
    let (margin, frame) = (8.0, element.frame);
    let edge = |place: f64, most: u32| ((place * scale).max(0.0) as u32).min(most.min(if most == one.width() { other.width() } else { other.height() }));
    let (left, right) = (edge(frame.x - margin, one.width()), edge(frame.x + frame.width + margin, one.width()));
    let (top, bottom) = (edge(frame.y - margin, one.height()), edge(frame.y + frame.height + margin, one.height()));
    let is_other = |(x, y): &(u32, u32)| one.get_pixel(*x, *y).0.iter().zip(other.get_pixel(*x, *y).0).any(|(a, b)| a.abs_diff(b) > 32);
    (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).filter(is_other).count()
}

async fn picture(phone: &mut Phone) -> Outcome<RgbaImage> {
    Ok(image::load_from_memory(&phone.picture().await?)?.to_rgba8())
}

/// Whether the frame can be seen and goes away, whether a finger still arrives while it is there, and whether a press comes later for it.
async fn mark(phone: &mut Phone) -> Outcome<String> {
    const SEEN: usize = 100;
    let first = first_page(phone).await?;
    let target = find(&first, PAGE)?;
    let start = Instant::now();
    let is_known = ax::token(phone.eyes(), target.object).await?.is_some();
    let token = ms(start);
    let bare = picture(phone).await?;
    phone.mark(target.object);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let framed = picture(phone).await?;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let after = picture(phone).await?;
    let (seen, left) = (differs(&bare, &framed, &target, first[0].frame.width), differs(&bare, &after, &target, first[0].frame.width));

    let mut arrived = 0;
    for _ in 0..TIMES {
        arrived += usize::from(there_and_back(phone, &Hand::Finger, true).await.is_ok());
    }
    let ((without, _), (with, _)) = (often(phone, Hand::Accessibility, false).await?, often(phone, Hand::Accessibility, true).await?);
    Ok(format!(
        "a press until the page changes: without, with a frame\t{without:.0}\t{with:.0}\tframe seen {} ({seen} pixels), gone {} ({left}), fingers arrived {arrived} of {TIMES}, its name {} in {token:.0} ms",
        seen > SEEN, left <= SEEN, if is_known { "told" } else { "NOT TOLD" },
    ))
}

/// A page that is moved on is read until two looks after the change agree. Were the change itself the first of them, would it be the same page?
async fn still(phone: &mut Phone) -> Outcome<String> {
    let mut last = first_page(phone).await?;
    let (mut now, mut sooner, mut right) = (Vec::new(), Vec::new(), 0);
    for _ in 0..TIMES {
        let middle = last[last.len() / 2].object;
        let start = Instant::now();
        if !ax::act(phone.eyes(), middle, Act::PageDown).await? {
            break;
        }
        let mut looks: Vec<(f64, Vec<Element>)> = Vec::new();
        while ms(start) < 1500.0 {
            let elements = page(phone, None).await?;
            if !looks.is_empty() || labels(&elements) != labels(&last) {
                looks.push((ms(start), elements));
            }
        }
        // two looks one after the other that agree, from the one with this number on
        let agree = |from: usize| looks.windows(2).skip(from).find(|pair| labels(&pair[0].1) == labels(&pair[1].1)).map(|pair| &pair[1]);
        let (Some((usual, _)), Some((early, there)), Some((_, end))) = (agree(1), agree(0), looks.last()) else { break };
        now.push(*usual);
        sooner.push(*early);
        right += usize::from(labels(there) == labels(end));
        last.clone_from(end);
    }
    let pages = now.len();
    Ok(format!("a page further down until it is still: third look, second look\t{:.0}\t{:.0}\tthe same page {right} of {pages} times", median(now), median(sooner)))
}

async fn keys(phone: &Phone) -> Outcome<UniversalHidServiceClient<Box<dyn idevice::ReadWrite>>> {
    let (mut tunnel, mut services) = (phone.way().tunnel.clone(), phone.way().services.clone());
    Ok(UniversalHidServiceClient::connect_rsd(&mut tunnel, &mut services).await?)
}

/// Return connects to the keyboard service first, although one that is connected waits for the next text.
async fn keyboard_for_return(phone: &mut Phone) -> Outcome<String> {
    let (mut anew, mut ready) = (Vec::new(), Vec::new());
    for _ in 0..TIMES {
        let start = Instant::now();
        let mut service = keys(phone).await?;
        let connected = ms(start);
        let mut keyboard = service.create_main_keyboard().await?;
        anew.push(ms(start));
        ready.push(ms(start) - connected);
        service.remove_main_keyboard(&mut keyboard).await?;
    }
    Ok(format!("a keyboard for Return: connected anew, waiting\t{:.0}\t{:.0}\tand 250 for iOS to notice it, both times", median(anew), median(ready)))
}

/// Puts the cursor into the search of Ayarlar.
async fn search(phone: &mut Phone) -> Outcome<Element> {
    let field = find(&first_page(phone).await?, SEARCH)?;
    ax::act(phone.eyes(), field.object, Act::Press).await?;
    let start = Instant::now();
    while ms(start) < 2000.0 {
        // it moves when it is used, and may be another one then
        if let Some(focused) = page(phone, None).await?.into_iter().find(|element| element.kind == 45 && element.is_focused) {
            return Ok(focused);
        }
    }
    Err("the search took no cursor".into())
}

/// How soon after it was attached a keyboard is heard. We wait 250 ms.
async fn keyboard_arrives(phone: &mut Phone) -> Outcome<String> {
    const D: u16 = 0x07;
    let field = search(phone).await?;
    let mut shortest = None;
    'waits: for wait in [250, 150, 100, 60, 30] {
        for _ in 0..3 {
            let mut service = keys(phone).await?;
            let before = ax::look_at(phone.eyes(), field.object).await?.value;
            let mut keyboard = service.create_main_keyboard().await?;
            tokio::time::sleep(Duration::from_millis(wait)).await;
            for pressed in [vec![KeyboardUsage::new(D)?], Vec::new()] {
                service.set_main_keyboard_usages(&mut keyboard, pressed).await?;
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
            let is_heard = ax::look_at(phone.eyes(), field.object).await?.value != before;
            service.remove_main_keyboard(&mut keyboard).await?;
            if !is_heard {
                break 'waits;
            }
        }
        shortest = Some(wait);
    }
    first_page(phone).await?;
    let shortest = shortest.map_or("none".to_owned(), |wait| wait.to_string());
    Ok(format!("a keyboard until iOS hears it: now, shortest that was heard 3 of 3 times\t250\t{shortest}\t"))
}

/// A text that is pasted and one that is set as the value of its field, and whether the app hears of the second one: then its search finds something.
async fn write(phone: &mut Phone) -> Outcome<String> {
    const SET_ATTRIBUTE: i64 = 3;
    const VALUE: i64 = 53;
    let field = search(phone).await?;
    let start = Instant::now();
    let typing = phone.prepare_typing(WORD).await?;
    phone.paste(typing, field.object, WORD).await?;
    let pasted = ms(start);
    phone.let_go();

    let field = search(phone).await?;
    let before = page(phone, None).await?;
    let start = Instant::now();
    let request = Request { kind: SET_ATTRIBUTE, attribute: VALUE, action: 0, object: Some(field.object), params: vec![("value", Param::Text(WORD.into()))], client: 0 };
    let answer = phone.eyes().ask(request).await?;
    let set = ms(start);
    let stands_there = ax::look_at(phone.eyes(), field.object).await?.value == WORD;
    let texts = |elements: &[Element]| elements.iter().filter(|element| element.object != field.object).map(|element| element.label.clone()).collect::<Vec<_>>();
    let is_heard = came(phone, &before, start).await.is_some_and(|came| texts(&came.elements) != texts(&before));
    first_page(phone).await?;
    Ok(format!("a text until it stands there: pasted, set\t{pasted:.0}\t{set:.0}\terror {}, stands there {stands_there}, the app heard of it {is_heard}", answer.error))
}
