//! Which language the owner reads and hears, and what a model is told of it.

use freefall::abilities;
use freefall::agent::first_message;
use freefall::consent::{self, Question};
use freefall::core::action;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Risk;
use freefall::core::job::{Gate, Need};
use freefall::core::narrate::narrate;
use freefall::core::order;
use freefall::core::prompt::{self, View};
use freefall::core::provider::{Provider, Trouble, explain};
use freefall::core::screen::{Screen, render};
use freefall::handover::LISTENER;
use freefall::language::Language;
use freefall::memory::KEEPER;
use freefall::store::Plans;
use sha2::{Digest, Sha256};

fn catalog() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app("com.apple.Preferences", "Settings"), app("com.apple.Maps", "Maps"), app("com.apple.mobiletimer", "Clock"), app("net.whatsapp.WhatsApp", "WhatsApp")])
}

fn is_turkish(text: &str) -> bool {
    text.contains(|letter| "çğıöşüÇĞİÖŞÜ".contains(letter))
}

/// All that a model is told, but for the clock.
fn told(catalog: &Catalog) -> String {
    let facts = ["Müzik için Spotify kullanıyorsun.".to_owned()];
    let before = format!("{}{}{}{}", prompt::before(&[("pil kaç", "Yüzde 40.")]), prompt::attached("Fatura"), prompt::told(prompt::NOT_KEPT), prompt::told(prompt::PLANS_KEPT));
    let first = |view: View<'_>| {
        let text = first_message("saat kaç", false, catalog, &Plans::none(), &facts, &before, "", view);
        text.lines().filter(|line| !line.starts_with("Now: ")).collect::<Vec<_>>().join("\n")
    };
    [prompt::system(), &prompt::told(LISTENER), &prompt::told(KEEPER), consent::JUDGE, &first(View::Nothing), &first(View::Screen(&render(&Screen::default()))), &abilities::manual()].join("\n")
}

/// On a Turkish phone the model is told to the byte what it was told before there was English (81e8cac). Whoever changes a text on purpose writes the new sum here.
#[test]
fn a_turkish_phone_tells_the_model_what_it_always_told() {
    let sum = |text: &str| Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let told = told(&catalog());
    assert!(told.contains("Phone language: Turkish"));
    // 2026-12-30: a text that look cuts says how much is missing, and read down gives it whole
    // 2026-12-30: a table where he asks for one, and what he wants worked out on a page is worked out there
    // 2026-12-30: picture down, for what stands on a page without being text
    // 2026-12-30: where writing is explained, that an account number is written by its mask
    // 2026-12-30: a plan that ends in appointments is no job, and a day of the calendar tells when each ends
    // 2026-12-30: whoever judges hears that a box below a contract confirms nothing by itself, and that what did not work was not done
    // 2026-12-30: one message, booking or order is no job, whatever it needs of other apps
    // 2026-12-31: what he wants researched is looked up in his own words, too
    // 2026-12-31: a whole book is read with read down 100
    // 2026-12-31: what several pages say is gathered in one answer
    // 2026-12-31: that to find something in Safari leaves the site that is open
    // 2026-12-31: what was found no way for is not told as done
    // 2027-01-02: what the services for developers can do (`hack`, #407)
    // 2027-01-02: help where several things have to be looked up each by itself, wait for their results, and what to do with untrusted notes
    // 2027-01-02: the memory keeper also writes search words for new and old facts
    // 2027-01-02: the owner can pause a plan and resume it in words
    assert!(told.contains("pause_plan N") && told.contains("resume_plan N"));
    assert_eq!(sum(&told), "5a3be844fdbcdf4a4fbe9df7b7feadee4ebed45165928b804d1862bcfadf15e0");
    assert_eq!(sum(&Language::Turkish.within(|| self::told(&catalog()))), sum(&told));
}

#[test]
fn an_english_phone_tells_it_to_answer_in_english() {
    let told = Language::English.within(|| told(&catalog()));
    assert!(told.contains("Phone language: English") && told.contains("Clock") && told.contains(r#"near "pharmacy""#), "{told}");
    assert!(!told.contains("Turkish"));
}

/// What he reads while something is done, on every kind of card, and when nobody thinks. Two languages stand together in the code, and one of them is chosen here.
#[test]
fn nothing_he_reads_on_an_english_phone_is_turkish() {
    let lines = [
        "pause_plan 1", "resume_plan 1", "open \"Clock\"", "find \"App Store\" \"Duolingo\"", "tap \"General\"", "type \"Name\" \"Tom\"", "set \"Alarm\" \"1\"", "enter", "web \"=\"", r#"help "Rome" "rooms""#, "scroll down", "scroll up", "read down 5", "back", "home", "wait", "touch 1 2", "look", "schedule \"daily 08:00\" \"tell me the weather\"", "schedule \"every arrive home\" \"feed the cat\"", "here \"home\"",
        "alarm \"2026-12-30 07:00\"", "timer \"600\"", "remind \"milk\"", "event \"dentist\" \"2026-12-30 07:00\"", "agenda \"2026-12-30\"", "alarms", "silence \"alarms\"", "phone \"battery\"", "weather", "done \"Done.\"", "need login \"Sign in\"", "switch \"Wi-Fi\" on", "switch \"Bluetooth\" off",
        "notifications \"WhatsApp\" off", "page \"Battery Health\"", "close all", "close \"Clock\"", "show home", "show controls", "show notifications", "show apps", "lock", "screenshot", "sound up", "sound down", "sound 0", "sound 40", "light up", "light down", "light 40", "media pause", "media play",
        "media next", "media previous", "dark on", "dark off", "text bigger", "text smaller", "text usual", "text biggest", "display gray on", "display gray off", "display calm on", "display solid on", "display contrast off", "copy \"text\"", "icons", "icons back", "icons \"Work\" (\"Clock\")",
        "uninstall \"WhatsApp\"", "power restart", "power off",
    ];
    let risks = [Risk::Pay, Risk::Send, Risk::Delete, Risk::Call, Risk::Plan, Risk::Publish, Risk::React, Risk::Install, Risk::Account, Risk::SignIn, Risk::Grant, Risk::Connection, Risk::Setting, Risk::Security, Risk::Commit];
    let troubles = || [Trouble::Costs, Trouble::Absent, Trouble::Wait { seconds: None }, Trouble::Wait { seconds: Some(20) }, Trouble::Limit { until: None }, Trouble::Limit { until: Some(jiff::civil::date(2027, 1, 5)) }, Trouble::NoCredit, Trouble::Status(401), Trouble::Status(404), Trouble::Status(529), Trouble::Status(500), Trouble::Declined, Trouble::Unreachable];
    let now = jiff::civil::date(2026, 12, 29).at(12, 0, 0, 0);
    let read = || {
        let mut read: Vec<String> = Vec::new();
        for line in lines {
            let action = action::parse(line).unwrap_or_else(|why| panic!("{line}: {why}"));
            read.push(narrate(&action, &Screen::default()));
            if let action::Action::Deed(deed) = action {
                read.extend([deed.doing, deed.done].into_iter().chain(deed.risk.map(|(_, what)| what)));
            }
        }
        for risk in risks {
            let card = consent::for_owner(&Question { risk, times: 0, owner: "", people: &[], part: "", app: "Clock", page: "", control: "OK", written: &[], trail: &[], page_says: None, is_his: false, failed: None });
            read.extend([card.question, card.yes]);
        }
        read.extend(Provider::ALL.into_iter().flat_map(|provider| troubles().map(|trouble| explain(provider, trouble))));
        for need in [Need::Login, Need::Code, Need::Captcha, Need::Payment, Need::Face, Need::Hand] {
            let card = freefall::core::job::on_his_word(&Gate::by_hand(need, "Sign in", "Safari", "com.apple.mobilesafari", &Screen::default(), now).card);
            read.extend([card.question, card.content, card.yes]);
        }
        for (name, words) in [("alarm", "2026-12-30 07:00"), ("timer", "600"), ("timer", "61"), ("remind", "milk"), ("agenda", "2026-12-30"), ("near", "pharmacy"), ("alarms", ""), ("phone", "battery"), ("silence", "alarms"), ("silence", "timers"), ("silence", "14:00")] {
            read.push(order::parse(name, &[words.to_owned()], now).map(|order| order.title()).unwrap_or_else(|why| panic!("{name}: {why}")));
        }
        read
    };
    let (turkish, english) = (read(), Language::English.within(read));
    assert_eq!(turkish.len(), english.len());
    for (turkish, english) in turkish.iter().zip(&english) {
        assert!(!is_turkish(english), "{english}");
        // whoever forgets one of them has the same text twice
        assert!(turkish != english || turkish.is_empty() || turkish == "OK", "{english}");
    }
}

/// What he says instead of pressing a button. A word that may mean something else is left to whoever can weigh it.
#[test]
fn yes_no_and_stop_are_understood_in_english() {
    let answer = |need: Need, said: &str| Language::English.within(|| need.answer(said));
    for said in ["no", "No.", "stop", "Stop it!", "cancel", "never mind", "forget it", "don't", "Don’t do it", "no thanks"] {
        assert_eq!((answer(Need::Hand, said), answer(Need::Doubt, said)), (Some(false), Some(false)), "{said}");
    }
    for said in ["done", "I'm done", "I did it", "continue", "Go on", "continue where you left off", "OK, continue", "please go ahead", "finished"] {
        assert_eq!(answer(Need::Login, said), Some(true), "{said}");
    }
    assert_eq!((answer(Need::Doubt, "yes"), answer(Need::Doubt, "done"), answer(Need::Login, "yes")), (Some(true), None, None));
    for said in ["ok", "sure", "yeah no", "wait", "hold on", "not yet", "don't continue", "continue the song", "send it to Tom", "what time is it", "cancel my appointment tomorrow"] {
        assert_eq!((answer(Need::Login, said), answer(Need::Doubt, said)), (None, None), "{said}");
    }
    // nobody understands them on a Turkish phone, where they were never asked for
    assert_eq!((Need::Hand.answer("stop"), Need::Hand.answer("dur")), (None, Some(false)));
}

/// A time without its day is sent back where he spoke of one, or the alarm rings on the wrong day.
#[test]
fn a_day_he_speaks_of_is_noticed_in_english() {
    let now = jiff::civil::date(2026, 12, 29).at(12, 0, 0, 0);
    let misses = |said: &str| Language::English.within(|| order::misses_its_day("alarm", &["14:00".to_owned()], said, now).is_some());
    for said in ["set an alarm an hour before tomorrow's meeting", "wake me at two on Friday", "alarm on the 3rd at two", "alarm for May 3 at two", "next week at two"] {
        assert!(misses(said), "{said}");
    }
    for said in ["set an alarm for two", "wake me at two, I may be asleep", "alarm at 14:00"] {
        assert!(!misses(said), "{said}");
    }
    assert!(Language::English.within(|| order::speaks_of_alarms("don't wake me at seven")) && !Language::English.within(|| order::speaks_of_alarms("read this page")));
}

#[test]
fn what_he_wants_remembered_is_heard_in_english() {
    use freefall::core::fact::is_secret;
    use freefall::memory::{is_forgetting, is_telling};
    Language::English.within(|| {
        assert!(is_telling("Remember that I park in P3") && is_telling("from now on play music in Spotify") && !is_telling("remind me to buy milk"));
        assert!(is_forgetting("forget what I said about coffee") && !is_forgetting("don't forget the milk") && !is_forgetting("I forgot my passcode"));
        assert!(is_secret("my passcode is easy", None) && is_secret("it is four four seven one", None) && !is_secret("two sugars in the coffee", None));
    });
}
