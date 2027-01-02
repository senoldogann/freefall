use jiff::civil::{DateTime, date, datetime};

use super::super::atlas::tests::{a_way_past, a_way_through};
use super::super::fact::{Name, New};
use super::*;

const TODAY: Date = date(2026, 12, 29);

fn ink() -> Ink {
    Ink::new([5; 32])
}

fn day(day: i8) -> DateTime {
    datetime(2026, 12, day, 9, 0, 0, 0)
}

// Habits

fn habit(pattern: &str, line: &str, last: i8) -> Habit {
    Habit::new(pattern, vec![line.to_owned()], day(last))
}

fn other(pattern: &str, of: &Habit) -> Habit {
    Habit { pattern: pattern.to_owned(), of: Some(of.pattern.clone()), ..of.clone() }
}

fn joined(own: &[Habit], new: &[Habit], had: &[Habit]) -> Vec<Habit> {
    let (ink, prints) = (ink(), ink().of_habits(had));
    let before = Before { ink: &ink, prints: &prints, begun: &Prints::new() };
    let (own, new) = still(own, new, &before);
    habits(&own, &new, &before)
}

fn lines(habits: &[Habit]) -> Vec<(&str, &str)> {
    let mut lines: Vec<(&str, &str)> = habits.iter().map(|habit| (habit.pattern.as_str(), habit.lines[0].as_str())).collect();
    lines.sort_unstable();
    lines
}

#[test]
fn an_empty_phone_gets_every_habit_with_its_other_ways() {
    let music = habit("müzik aç", "open \"Spotify\"", 20);
    let had = [music.clone(), other("şarkı çal", &music), habit("* ara", "find \"Safari\" \"*1\"", 25)];
    let all = joined(&[], &had, &[]);
    assert_eq!(all.len(), 3);
    assert!(had.iter().all(|habit| all.contains(habit)));
    // the same once more changes nothing, not even the order
    assert_eq!(joined(&all, &had, &had), all);
    assert_eq!(joined(&all, &had, &[]), all, "it ended before it was written down that it was taken");
}

#[test]
fn of_two_for_one_request_the_newer_use_wins_whole() {
    let (old, new) = (habit("Müzik aç", "open \"Müzik\"", 10), habit("müzik aç", "open \"Spotify\"", 12));
    let (old_words, new_words) = (other("şarkı çal", &old), other("bir şeyler çal", &new));
    let expected = [("bir şeyler çal", "open \"Spotify\""), ("müzik aç", "open \"Spotify\"")];
    let (old, new) = ([old, old_words], [new, new_words]);
    assert_eq!(lines(&joined(&old, &new, &[])), expected);
    assert_eq!(lines(&joined(&new, &old, &[])), expected);
}

#[test]
fn what_one_side_has_learned_anew_wins_over_what_the_other_only_used() {
    let had = habit("müzik aç", "open \"Müzik\"", 10);
    let (used, learned) = (Habit { last: day(20), ..had.clone() }, habit("müzik aç", "open \"Spotify\"", 15));
    assert_eq!(lines(&joined(std::slice::from_ref(&used), std::slice::from_ref(&learned), std::slice::from_ref(&had))), [("müzik aç", "open \"Spotify\"")]);
    assert_eq!(lines(&joined(&[learned], &[used], &[had])), [("müzik aç", "open \"Spotify\"")]);
}

#[test]
fn a_habit_that_was_forgotten_on_one_side_does_not_come_back_from_the_other() {
    let (kept, gone) = (habit("* ara", "find \"Safari\" \"*1\"", 20), habit("müzik aç", "open \"Spotify\"", 20));
    let had = [kept.clone(), gone.clone(), other("şarkı çal", &gone)];
    // he used it since, and forgot it after that
    let used = [vec![kept.clone(), Habit { last: day(27), ..gone.clone() }], vec![other("şarkı çal", &gone)]].concat();
    for (own, new) in [(&used[..], &[kept.clone()][..]), (&[kept.clone()][..], &used[..])] {
        assert_eq!(joined(own, new, &had), std::slice::from_ref(&kept));
    }
    // the Mac never had it, so nobody has forgotten it there
    assert_eq!(joined(&used, std::slice::from_ref(&kept), std::slice::from_ref(&kept)).len(), 3);
    // learned anew with other lines
    let anew = habit("müzik aç", "open \"Deezer\"", 28);
    assert_eq!(joined(std::slice::from_ref(&kept), &[kept.clone(), anew.clone()], &had), [anew, kept]);
}

#[test]
fn another_way_of_saying_one_thing_is_no_second_meaning_of_another() {
    let (music, radio) = (habit("müzik aç", "open \"Spotify\"", 20), habit("radyo aç", "open \"Radyo\"", 25));
    let all = joined(&[music.clone(), other("bir şey çal", &music)], &[radio.clone(), other("bir şey çal", &radio)], &[]);
    assert_eq!(all.iter().filter(|habit| habit.pattern == "bir şey çal").map(|habit| habit.lines[0].as_str()).collect::<Vec<_>>(), ["open \"Radyo\""]);
    // his own words for one count more than what somebody thought up for the other
    let own = habit("bir şey çal", "open \"Müzik\"", 1);
    let all = joined(&[own], &[radio.clone(), other("bir şey çal", &radio)], &[]);
    assert_eq!(all.iter().filter(|habit| habit.pattern == "bir şey çal").map(|habit| habit.lines[0].as_str()).collect::<Vec<_>>(), ["open \"Müzik\""]);
}

#[test]
fn no_more_habits_than_a_mac_would_keep() {
    // words that are no order, no name and no courtesy
    let many = |start: char, last: i8| -> Vec<Habit> { (0..300).map(|number| habit(&format!("{start}{number} göster"), "look", last)).collect() };
    let all = joined(&many('a', 10), &many('b', 20), &[]);
    assert_eq!((all.len(), all.iter().filter(|habit| habit.pattern.starts_with('b')).count()), (habit::MOST_HABITS, 300));
}

// Facts

fn fact(text: &str, slot: &str, name: Option<(&str, &str)>) -> New {
    New { text: text.into(), slot: (!slot.is_empty()).then(|| slot.into()), name: name.map(|(said, means)| Name { said: said.into(), means: means.into() }), quote: format!("dedi ki {text}"), source: Source::Said, until: None, is_on_purpose: true, asked: Vec::new() }
}

/// A sentence, its slot, whom he means by what, and the day of December.
type Told = (&'static str, &'static str, Option<(&'static str, &'static str)>, i8);

/// A memory that learned these one after the other, each on its day.
fn memory(told: &[Told]) -> Memory {
    told.iter().fold(Memory::default(), |memory, (text, slot, name, since)| fact::learned(&memory, &fact(text, slot, *name), date(2026, 12, *since)))
}

fn all_facts(own: &Memory, new: &Memory, had: &Memory) -> Memory {
    facts(own, new, &Before { ink: &ink(), prints: &ink().of_facts(had, TODAY), begun: &Prints::new() }, TODAY)
}

fn live(memory: &Memory) -> Vec<&str> {
    let mut texts: Vec<&str> = memory.facts.iter().filter(|fact| fact::is_live(fact, TODAY)).map(|fact| fact.text.as_str()).collect();
    texts.sort_unstable();
    texts
}

const MOTHER: Told = ("Annem dediğin kişi Fatma Hanım.", "", Some(("annem", "Fatma Hanım")), 5);
const SPOTIFY: Told = ("Müzik için Spotify kullanıyorsun.", "music app", None, 10);
const DEEZER: Told = ("Müzik için Deezer kullanıyorsun.", "music app", None, 20);
const COFFEE: Told = ("Kahveyi sütlü içiyorsun.", "", None, 12);

fn forget(memory: &Memory, text: &str, on: i8) -> Memory {
    let ids: Vec<u32> = memory.facts.iter().filter(|fact| fact.text == text).map(|fact| fact.id).collect();
    fact::forgotten(memory, &ids, date(2026, 12, on))
}

#[test]
fn an_empty_phone_gets_every_fact_as_it_was() {
    let mac = memory(&[MOTHER, SPOTIFY, COFFEE]);
    let all = all_facts(&Memory::default(), &mac, &Memory::default());
    assert_eq!(all, mac);
    for had in [&mac, &Memory::default()] {
        assert_eq!(all_facts(&all, &mac, had), all, "twice the same");
    }
}

#[test]
fn of_two_facts_in_one_slot_one_is_left() {
    let (old, new) = (memory(&[MOTHER, SPOTIFY]), memory(&[COFFEE, DEEZER]));
    for (own, other) in [(&old, &new), (&new, &old)] {
        let all = all_facts(own, other, &Memory::default());
        assert_eq!(live(&all), [MOTHER.0, COFFEE.0, DEEZER.0].into_iter().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>());
        let ids: BTreeSet<u32> = all.facts.iter().map(|fact| fact.id).collect();
        assert_eq!((ids.len(), ids.last().copied()), (all.facts.len(), Some(all.last_id)), "no number is there twice");
    }
    // what he has fixed stays, however old it is
    let fixed = fact::locked(&old, 2, true);
    for (own, other) in [(&fixed, &new), (&new, &fixed)] {
        assert!(live(&all_facts(own, other, &Memory::default())).contains(&SPOTIFY.0));
    }
    // a guess does not overtake what he said
    let guess = Memory { facts: new.facts.iter().map(|fact| Fact { source: Source::Counted, ..fact.clone() }).collect(), ..new.clone() };
    for (own, other) in [(&old, &guess), (&guess, &old)] {
        let all = all_facts(own, other, &Memory::default());
        assert!(live(&all).contains(&SPOTIFY.0) && !all.facts.iter().any(|fact| fact.text == DEEZER.0), "{all:?}");
    }
}

#[test]
fn a_fact_that_was_forgotten_on_one_side_is_gone_on_the_other_with_its_words() {
    let said = |memory: &Memory| Memory { facts: memory.facts.iter().map(|fact| Fact { quote: "annem Fatma Hanım kahveyi sütlü içtiğimi bilir".into(), ..fact.clone() }).collect(), ..memory.clone() };
    let had = said(&memory(&[MOTHER, COFFEE]));
    let less = forget(&had, MOTHER.0, 28);
    for (own, new) in [(&had, &less), (&less, &had)] {
        let all = all_facts(own, new, &had);
        assert_eq!(live(&all), [COFFEE.0]);
        assert!(!serde_json::to_string(&all).expect("written").contains("Fatma"), "{all:?}");
        assert!(!all.gone.is_empty(), "nobody learns it again by himself");
    }
    // the prints are gone with a phone that was set up anew, but the mark is not
    assert_eq!(live(&all_facts(&less, &had, &Memory::default())), [COFFEE.0]);
    // told again since
    let again = fact::learned(&less, &fact(MOTHER.0, MOTHER.1, MOTHER.2), TODAY);
    for (own, new) in [(&again, &less), (&less, &again)] {
        assert_eq!(live(&all_facts(own, new, &less)), [MOTHER.0, COFFEE.0]);
    }
}

#[test]
fn a_fact_that_is_over_on_the_mac_is_over_on_the_phone_and_takes_nobody_along() {
    let had = memory(&[MOTHER, SPOTIFY]);
    let after = fact::learned(&had, &fact(DEEZER.0, DEEZER.1, None), date(2026, 12, 20));
    assert_eq!(live(&all_facts(&had, &after, &had)), [MOTHER.0, DEEZER.0].into_iter().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>());
    // only this phone knows it, so nobody has forgotten it on the Mac
    let own = memory(&[MOTHER, SPOTIFY, COFFEE]);
    assert!(live(&all_facts(&own, &had, &had)).contains(&COFFEE.0));
}

#[test]
fn a_lock_goes_along_and_is_not_lost() {
    let plain = memory(&[SPOTIFY]);
    let fixed = fact::locked(&plain, 1, true);
    for (own, new) in [(&plain, &fixed), (&fixed, &plain)] {
        let all = all_facts(own, new, &plain);
        assert_eq!((all.facts.len(), all.facts[0].is_locked), (1, true));
    }
}

// Maps

const PANO: &str = "fi.pano";

fn seen(app: &str, times: usize, last: i8) -> Atlas {
    (0..times).fold(Atlas::default(), |atlas, _| atlas::learned(&atlas, &a_way_through(app), date(2026, 12, last)))
}

fn all_maps(own: &Atlas, new: &Atlas, had: &Atlas) -> Atlas {
    maps(own, new, &Before { ink: &ink(), prints: &ink().of_maps(had), begun: &Prints::new() })
}

#[test]
fn maps_are_joined_app_by_app() {
    let (own, new) = (seen("fi.bir", 1, 20), seen(PANO, 1, 10));
    let all = all_maps(&own, &new, &Atlas::default());
    assert_eq!(all.maps.len(), 2);
    assert_eq!(all_maps(&all, &new, &new), all, "twice the same");
    // forgotten on one side
    assert_eq!(all_maps(&own, &new, &new), own);
    assert_eq!(all_maps(&all, &Atlas::default(), &new), own);
}

#[test]
fn one_visit_of_yesterday_does_not_replace_a_map_that_is_known_by_heart() {
    let (rich, poor) = (seen(PANO, 6, 10), seen(PANO, 1, 28));
    for (own, new) in [(&rich, &poor), (&poor, &rich)] {
        assert_eq!(all_maps(own, new, &Atlas::default()), rich);
    }
    // both have grown from the same one, and what the newer one lacks was not there any more
    let grown = atlas::learned(&rich, &a_way_past(PANO, "Yeni"), date(2026, 12, 28));
    for (own, new) in [(&rich, &grown), (&grown, &rich)] {
        assert_eq!(all_maps(own, new, &rich), grown);
    }
}

// Prints

#[test]
fn nobody_can_try_out_what_a_print_is_of_without_the_key() {
    let habit = [habit("müzik aç", "open \"Spotify\"", 20)];
    assert_ne!(ink().of_habits(&habit), Ink::new([6; 32]).of_habits(&habit));
    assert_ne!(ink().print(&["ab", "c"]), ink().print(&["a", "bc"]));
}

// Found by whoever read it to break it

#[test]
fn another_way_of_saying_it_that_was_found_later_comes_along() {
    let music = habit("müzik aç", "open \"Spotify\"", 20);
    let mac = habit::rephrased(std::slice::from_ref(&music), "müzik aç", &["şarkı çal".to_owned()]);
    for (own, new) in [(std::slice::from_ref(&music), &mac[..]), (&mac[..], std::slice::from_ref(&music))] {
        let all = joined(own, new, std::slice::from_ref(&music));
        assert_eq!(lines(&all), [("müzik aç", "open \"Spotify\""), ("şarkı çal", "open \"Spotify\"")]);
        assert!(all[0].is_rephrased, "nobody has to think about it again");
    }
}

#[test]
fn what_is_over_on_the_phone_goes_when_the_mac_has_forgotten_it() {
    let mac = Memory { facts: memory(&[COFFEE]).facts.into_iter().map(|fact| Fact { until: Some(date(2026, 12, 27)), ..fact }).collect(), last_id: 1, ..Memory::default() };
    let nothing = Memory { last_id: 1, ..Memory::default() };
    let on_the = |day: Date, own: &Memory, new: &Memory, prints: &Prints| (facts(own, new, &Before { ink: &ink(), prints, begun: &Prints::new() }, day), ink().of_facts(new, day));
    // it was live when it came
    let (phone, prints) = on_the(date(2026, 12, 26), &Memory::default(), &mac, &Prints::new());
    assert_eq!(phone.facts.len(), 1);
    assert!(on_the(TODAY, &phone, &nothing, &prints).0.facts.is_empty());
    // and the same with a round in between, in which it was over on both sides
    let (phone, prints) = on_the(TODAY, &phone, &mac, &prints);
    assert_eq!(phone.facts.len(), 1);
    assert!(on_the(TODAY, &phone, &nothing, &prints).0.facts.is_empty());
    // told again on the phone, while it is over on the Mac
    let over = fact::learned(&memory(&[SPOTIFY]), &fact(DEEZER.0, DEEZER.1, None), date(2026, 12, 20));
    let (phone, prints) = on_the(TODAY, &Memory::default(), &over, &Prints::new());
    let again = fact::learned(&phone, &fact(SPOTIFY.0, SPOTIFY.1, None), TODAY);
    assert_eq!(live(&on_the(TODAY, &again, &over, &prints).0), [SPOTIFY.0]);
}

#[test]
fn a_lock_that_was_taken_off_is_off_on_both_sides() {
    let fixed = fact::locked(&memory(&[SPOTIFY]), 1, true);
    let free = fact::locked(&fixed, 1, false);
    for (own, new) in [(&fixed, &free), (&free, &fixed)] {
        assert!(!all_facts(own, new, &fixed).facts[0].is_locked);
    }
    // and then he said something else
    let after = fact::learned(&free, &fact(DEEZER.0, DEEZER.1, None), date(2026, 12, 20));
    assert_eq!(live(&all_facts(&fixed, &after, &fixed)), [DEEZER.0]);
    assert_eq!(live(&all_facts(&after, &fixed, &fixed)), [DEEZER.0]);
}

#[test]
fn what_was_cleaned_or_learned_in_a_map_on_the_same_day_counts() {
    let had = seen(PANO, 2, 28);
    let changed = atlas::learned(&had, &a_way_past(PANO, "Yeni"), date(2026, 12, 28));
    assert_ne!(had, changed);
    for (own, new) in [(&had, &changed), (&changed, &had)] {
        assert_eq!(all_maps(own, new, &had), changed);
    }
}

#[test]
fn what_he_tells_again_on_the_day_he_forgot_it_comes_along() {
    let mac = forget(&memory(&[SPOTIFY]), SPOTIFY.0, 28);
    let phone = all_facts(&memory(&[SPOTIFY]), &mac, &memory(&[SPOTIFY]));
    let again = fact::learned(&mac, &fact(DEEZER.0, DEEZER.1, None), date(2026, 12, 28));
    assert_eq!(live(&all_facts(&phone, &again, &mac)), [DEEZER.0]);
}

#[test]
fn a_sentence_that_got_its_slot_later_leaves_one_fact_in_it() {
    let plain = memory(&[(SPOTIFY.0, "", None, 10)]);
    let (phone, mac) = (fact::learned(&plain, &fact(DEEZER.0, DEEZER.1, None), date(2026, 12, 20)), memory(&[SPOTIFY]));
    assert_eq!(live(&all_facts(&phone, &mac, &plain)), [DEEZER.0]);
}

#[test]
fn what_was_forgotten_later_on_one_side_goes_on_the_other_also_if_that_learned_it_by_itself() {
    let known = memory(&[COFFEE]);
    let mac = forget(&known, COFFEE.0, 20);
    for (own, new) in [(&known, &mac), (&mac, &known)] {
        let all = all_facts(own, new, &Memory::default());
        assert!(live(&all).is_empty() && !all.gone.is_empty(), "{all:?}");
    }
    // he told the phone again since
    let again = fact::learned(&Memory::default(), &fact(COFFEE.0, COFFEE.1, None), date(2026, 12, 25));
    assert_eq!(live(&all_facts(&again, &mac, &Memory::default())), [COFFEE.0]);
}

#[test]
fn other_words_for_something_else_do_not_bring_a_forgotten_habit_back() {
    let spotify = habit("müzik aç", "open \"Spotify\"", 10);
    // he forgot that here, and "müzik aç" is another way of saying something new
    let music = habit("şarkı çal", "open \"Müzik\"", 20);
    let own = [music.clone(), other("müzik aç", &music)];
    assert_eq!(lines(&joined(&own, std::slice::from_ref(&spotify), std::slice::from_ref(&spotify))), [("müzik aç", "open \"Müzik\""), ("şarkı çal", "open \"Müzik\"")]);
}

#[test]
fn a_sentence_that_he_wrote_anew_takes_the_place_of_the_old_one_at_once() {
    // nobody knows yet whom the new one is about
    for (told, since) in [(MOTHER, 5), (COFFEE, 12)] {
        let old = memory(&[told]);
        for day in [since, 20] {
            let mac = fact::changed(&old, 1, "Annem dediğin kişi Lale Örnek.", date(2026, 12, day));
            for had in [&Memory::default(), &old] {
                assert_eq!(live(&all_facts(&old, &mac, had)), ["Annem dediğin kişi Lale Örnek."], "written on day {day}");
            }
            // and back again
            let back = fact::changed(&mac, 1, told.0, TODAY);
            assert_eq!(live(&all_facts(&all_facts(&old, &mac, &old), &back, &mac)), [told.0]);
        }
    }
}

#[test]
fn of_two_that_weigh_the_same_the_one_that_is_over_somewhere_loses() {
    let old = memory(&[(SPOTIFY.0, SPOTIFY.1, None, 20)]);
    let mac = fact::learned(&fact::ended(&old, &[1], date(2026, 12, 20)), &fact(DEEZER.0, DEEZER.1, None), date(2026, 12, 20));
    for (own, new) in [(&old, &mac), (&mac, &old)] {
        assert_eq!(live(&all_facts(own, new, &Memory::default())), [DEEZER.0]);
    }
}

#[test]
fn asked_words_travel_along_and_are_forgotten_with_their_fact() {
    let plain = memory(&[COFFEE]);
    let with_words = fact::with_asked(&plain, &[(1, vec!["latte".into(), "espresso".into()])], TODAY);
    // backfilled words reach the other side, and an older copy without them does not wipe them out
    for (own, new) in [(&plain, &with_words), (&with_words, &plain)] {
        let joined = all_facts(own, new, &plain);
        assert_eq!(joined.facts[0].asked, ["latte", "espresso"]);
    }
    // forgetting the fact on one side removes its asked words on the other side, too
    let gone = forget(&with_words, COFFEE.0, 28);
    for (own, new) in [(&with_words, &gone), (&gone, &with_words)] {
        let joined = all_facts(own, new, &with_words);
        assert!(joined.facts.is_empty());
        assert!(!serde_json::to_string(&joined).expect("written").contains("latte"));
    }
}
