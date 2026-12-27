//! Steps that did not fit at first although they were right: whoever thinks must not have to think again for them.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::agent::{Errand, Outcome, Start, read};
use freefall::core::guard::OWN;
use freefall::core::screen::{Screen, reads_the_same};
use freefall::ports::Device;
use phone::request::{Team, carry_out, carry_out_from, carry_out_on};
use phone::scene::Scene;
use phone::{Fate, Pace, World};
use tokio::sync::mpsc;

/// WhatsApp with a list of talks that makes way for what a search finds, and a page that is longer than the screen.
fn world() -> World {
    let filler: String = (0..40).map(|index| format!("button Grup {index} -> biri\n")).collect();
    let talk: String = (0..40).map(|index| format!("text Mesaj {index}.\n")).collect();
    let scene = format!(
        "== net.whatsapp.WhatsApp WhatsApp\n# liste\ntitle Sohbetler\nsearch Ara\nbutton Baran -> baran\nbutton Ayşe -> ayşe\nbutton Mehmet Ali, Selam -> mehmet ali\nbutton Ayla Selin, Olur -> selin\n{filler}button Ali Mehmet, Tamam -> biri\n\n# results\nsearch Ara\nbutton Kapat -> back\n~button Baran, Selam -> baran\n~button Elif Kaya, Tamam -> biri\n\
         [none] text Sonuç yok\n# baran\nback Geri\ntitle Baran\nbutton Görüntülü ara\nbutton Sesli ara\n# biri\nback Geri\ntitle Biri\n\
         # ayşe\nback Geri\ntitle Ayşe\n{talk}field Yaz\n# mehmet ali\nback Geri\ntitle Mehmet Ali\n# selin\nback Geri\ntitle Ayla Selin\n\
         == fi.pano Pano\n# pano\ntitle Pano\nbutton Şimdi değil\nbutton Ekle -> !eklendi; +denied\n"
    );
    World::staged(Scene::read(&scene), &[], &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO })
}

#[tokio::test(start_paused = true)]
async fn what_a_search_finds_takes_the_place_of_the_list() {
    let world = world();
    let report = carry_out(&world, "Baran'ı aç", Vec::new(), &mut Team::new(&["find \"WhatsApp\" \"Baran\"", "tap \"Baran\"", "done \"Açık.\""], &["harmless"])).await;
    assert_eq!((report.thoughts, world.page().as_str(), report.gap), (1, "baran", None));
}

#[tokio::test(start_paused = true)]
async fn what_was_found_stays_there_for_whoever_looks_for_a_name_in_vain() {
    let world = world();
    let mut team = Team::new(&["find \"WhatsApp\" \"Elif\"", "tap \"Elif Su\""], &["harmless"]);
    team.claude.then(&["tap \"Elif Kaya\"", "done \"Açık.\""]);
    let report = carry_out(&world, "Elif'i aç", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("there is no \"Elif Su\"") && team.claude.asked[1].contains("button \"Elif Kaya, Tamam\""), "{}", team.claude.asked[1]);
    assert_eq!((report.thoughts, world.page().as_str()), (2, "biri"));
}

#[tokio::test(start_paused = true)]
async fn fewer_words_of_the_same_search_are_written_too() {
    let world = world();
    let mut team = Team::new(&["find \"WhatsApp\" \"eski Baran\"", "find \"WhatsApp\" \"Baran\"", "look"], &["harmless"]);
    team.claude.then(&["done \"Bulundu.\""]);
    carry_out(&world, "Baran'ı bul", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("search \"Ara\" = Baran\n") && team.claude.asked[1].contains("Baran, Selam"), "{}", team.claude.asked[1]);
}

/// "Ara" on somebody's card calls him. Seen on the phone on 2026-12-27, where only the question to the owner kept a search from calling.
#[tokio::test(start_paused = true)]
async fn looking_for_somebody_calls_nobody() {
    let scene = "== net.whatsapp.WhatsApp WhatsApp\n# liste\ntitle Kişiler\nsearch Ara\nbutton Baran -> baran\nbutton Elif Kaya -> elif\n\
                 # baran\nback Kişiler\ntitle Baran\nbutton Mesaj\nbutton Ara -> !called\n# elif\nback Kişiler\ntitle Elif Kaya\n";
    let world = World::staged(Scene::read(scene), &[], &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let mut team = Team::new(&["open \"WhatsApp\"", "tap \"Baran\"", "find \"WhatsApp\" \"Elif\"", "tap \"Elif Kaya\"", "done \"Açık.\""], &["harmless"]);
    let report = carry_out(&world, "Elif'i göster", Vec::new(), &mut team).await;
    assert_eq!((world.facts(), report.thoughts, world.page().as_str()), (Vec::<String>::new(), 1, "elif"));
}

#[tokio::test(start_paused = true)]
async fn nobody_waits_for_results_that_will_not_come() {
    let (world, start) = (world(), tokio::time::Instant::now());
    let mut team = Team::new(&["find \"WhatsApp\" \"Selim\"", "look"], &["harmless"]);
    team.claude.then(&["fail \"Yok.\""]);
    carry_out(&world, "Selim'i bul", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("Sonuç yok") && start.elapsed() < Duration::from_millis(2500), "{:?}", start.elapsed());
}

/// On 2026-12-27 a name that was nowhere in WhatsApp was looked for in all that stood below the empty results, twice, for 20 s.
#[tokio::test(start_paused = true)]
async fn what_a_search_has_found_is_gone_through_once_at_most() {
    let ideas = (0..60).map(|index| format!("button Grup {index}\n")).collect::<String>();
    let scene = |results: &str| format!("== net.whatsapp.WhatsApp WhatsApp\n# liste\ntitle Sohbetler\nsearch Ara\nbutton Baran -> baran\n# results\nsearch Ara\nbutton Kapat -> back\n{results}# baran\nback Geri\ntitle Baran\n");
    // the results, whether he is among them, and how often the page is moved for that
    let cases = [(format!("[none] text Sonuç yok\n{ideas}"), false, 0), (ideas.clone(), false, 6), (format!("{ideas}~button Selim Su -> baran\n"), true, 5)];
    for (results, is_there, moves) in cases {
        let world = World::staged(Scene::read(&scene(&results)), &[], &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
        let mut team = Team::new(&["find \"WhatsApp\" \"Selim Su\"", "tap \"Selim Su\"", "done \"Açık.\""], &["harmless"]);
        team.claude.then(&["fail \"Yok.\""]);
        carry_out(&world, "Selim'i bul", Vec::new(), &mut team).await;
        assert_eq!((world.page().as_str() == "baran", team.claude.asked.len(), world.moves()), (is_there, if is_there { 1 } else { 2 }, moves));
    }
}

/// Whoever read on in the results is below the first of them, and the first may have the name in another order.
#[tokio::test(start_paused = true)]
async fn the_first_results_of_a_search_are_seen_again() {
    let ideas = (0..60).map(|index| format!("button Grup {index}\n")).collect::<String>();
    let scene = |first: &str| format!("== net.whatsapp.WhatsApp WhatsApp\n# liste\ntitle Sohbetler\nsearch Ara\n# results\nsearch Ara\nbutton Kapat -> back\nbutton {first} -> baran\n{ideas}# baran\nback Geri\ntitle Baran\n");
    let world = |first: &str| World::staged(Scene::read(&scene(first)), &[], &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let above = world("Selim Su");
    let mut team = Team::new(&["find \"WhatsApp\" \"Selim Su\"", "scroll down", "scroll down", "tap \"Selim Su\"", "done \"Açık.\""], &["harmless"]);
    carry_out(&above, "Selim'i bul", Vec::new(), &mut team).await;
    assert_eq!(above.page().as_str(), "baran");
    let mut team = Team::new(&["find \"WhatsApp\" \"Selim Su\"", "tap \"Selim Su\""], &["harmless"]);
    team.claude.then(&["fail \"Yok.\""]);
    carry_out(&world("Su Selim"), "Selim'i bul", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("only \"Su Selim\""), "{}", team.claude.asked[1]);
}

#[tokio::test(start_paused = true)]
async fn a_name_further_up_is_found_as_well() {
    let world = world();
    let report = carry_out(&world, "Baran'ı aç", Vec::new(), &mut Team::new(&["open \"WhatsApp\"", "scroll down", "scroll down", "scroll down", "tap \"Baran\"", "done \"Açık.\""], &["harmless"])).await;
    assert_eq!((report.thoughts, world.page().as_str()), (1, "baran"));
}

#[tokio::test(start_paused = true)]
async fn what_is_still_there_is_not_pressed_again_by_itself() {
    let world = world();
    let mut team = Team::new(&["open \"Pano\"", "tap \"Ekle\""], &["harmless"]);
    team.claude.then(&["done \"Eklendi.\""]);
    let report = carry_out(&world, "Panoya ekle", Vec::new(), &mut team).await;
    assert_eq!((report.thoughts, world.facts()), (2, vec!["eklendi".to_owned()]));
}

/// A talk is read at its end, and old messages must not pass for the latest.
#[tokio::test(start_paused = true)]
async fn whoever_looks_in_vain_in_a_talk_stays_at_its_end() {
    let world = world();
    let mut team = Team::new(&["open \"WhatsApp\"", "tap \"Ayşe\"", "scroll down", "scroll down", "scroll down", "scroll down", "tap \"Konum\""], &["harmless"]);
    team.claude.then(&["done \"Açık.\""]);
    carry_out(&world, "Ayşe'yi aç", Vec::new(), &mut team).await;
    let told = &team.claude.asked[1];
    assert!(told.contains("there is no \"Konum\"") && told.contains("Mesaj 39.") && !told.contains("Mesaj 0."), "{told}");
}

#[tokio::test(start_paused = true)]
async fn a_name_goes_before_the_same_words_in_another_order() {
    let world = world();
    let open = async |name: &'static [&'static str]| carry_out(&world, "Sohbeti aç", Vec::new(), &mut Team::new(name, &["harmless"])).await.thoughts;
    assert_eq!((open(&["open \"WhatsApp\"", "tap \"Ali Mehmet\"", "done \"Açık.\""]).await, world.page().as_str()), (1, "biri"));
    // that may be somebody else, so whoever thinks sees the name before anything happens there
    let mut team = Team::new(&["home", "open \"WhatsApp\"", "tap \"Selin Ayla\"", "type \"Yaz\" \"Geliyorum\""], &["harmless"]);
    team.claude.then(&["tap \"Ayla Selin, Olur\"", "done \"Açık.\""]);
    let thoughts = carry_out(&world, "Sohbeti aç", Vec::new(), &mut team).await.thoughts;
    assert!(team.claude.asked[1].contains("only \"Ayla Selin, Olur\""), "{}", team.claude.asked[1]);
    assert_eq!((thoughts, world.page().as_str()), (2, "selin"));
}

/// In a chat the buttons that call say "ara", too.
#[tokio::test(start_paused = true)]
async fn whoever_looks_for_somebody_calls_nobody() {
    let world = world();
    let report = carry_out(&world, "Elif'i aç", Vec::new(), &mut Team::new(&["open \"WhatsApp\"", "tap \"Baran\"", "find \"WhatsApp\" \"Elif\"", "tap \"Elif Kaya\"", "done \"Açık.\""], &["harmless"])).await;
    assert_eq!((report.thoughts, world.page().as_str()), (1, "biri"));
}

#[tokio::test(start_paused = true)]
async fn an_app_without_a_search_says_so() {
    let world = world();
    let mut team = Team::new(&["find \"Pano\" \"kar\""], &["harmless"]);
    team.claude.then(&["fail \"Yok.\""]);
    carry_out(&world, "Pano'da kar ara", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("shows no search here") && team.claude.asked[1].contains("Şimdi değil"), "{}", team.claude.asked[1]);
}

#[tokio::test(start_paused = true)]
async fn a_link_nobody_may_follow_leads_to_the_app_at_least() {
    let world = world();
    let mut team = Team::new(&["open \"Pano\" at \"https://pano.example/kar\"", "tap \"Kar\""], &["harmless"]);
    team.claude.then(&["done \"Açık.\""]);
    let report = carry_out(&world, "Panoyu aç", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("does not open such links") && team.claude.asked[1].contains("Şimdi değil"), "{}", team.claude.asked[1]);
    assert_eq!(report.way, ["open \"Pano\"", "look", "done \"Açık.\""]);
}

/// Apple does not give its weather to our app, so its own is read, and nobody has to say that first.
#[tokio::test(start_paused = true)]
async fn the_weather_that_our_app_may_not_tell_is_read_in_that_of_apple() {
    let (hands, mut errands) = mpsc::unbounded_channel::<Errand>();
    tokio::spawn(async move {
        while let Some(errand) = errands.recv().await {
            let _ = errand.reply.send(Err("no weather".into()));
        }
    });
    let (world, mut team) = (World::new(), Team::new(&["weather \"2026-12-26\"", "look"], &["harmless"]));
    team.claude.then(&["answer \"Bulutlu.\""]);
    let report = carry_out_on(&mut world.phone(&Fate::new(&[])), "Hava nasıl", Vec::new(), Some(hands), &mut team).await;
    assert!(team.claude.asked[1].contains("Bugün, Bulutlu, 1° / -3°"), "{}", team.claude.asked[1]);
    assert_eq!((report.thoughts, report.outcome, report.way[0].as_str()), (2, Outcome::Answer("Bulutlu.".into()), "open \"Hava Durumu\""));
}

/// Not everybody who thinks can search the internet, and then the app of Apple is asked for another place, too.
#[tokio::test(start_paused = true)]
async fn the_weather_of_another_place_is_searched_in_the_app_where_nobody_can_ask_the_internet() {
    let (hands, mut errands) = mpsc::unbounded_channel::<Errand>();
    tokio::spawn(async move {
        while let Some(errand) = errands.recv().await {
            let _ = errand.reply.send(Err("no weather".into()));
        }
    });
    let scene = "== com.apple.weather Hava Durumu\n# liste\ntitle Hava Durumu\nsearch Ara\n# results\nsearch Ara\nbutton Oulu, Bulutlu -> liste\n";
    let world = World::staged(Scene::read(scene), &[], &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let mut team = Team::new(&["weather \"2026-12-26\" \"Oulu\""], &["harmless"]);
    team.claude.then(&["answer \"Bulutlu.\""]);
    let report = carry_out_on(&mut world.phone(&Fate::new(&[])), "Oulu'da hava nasıl", Vec::new(), Some(hands), &mut team).await;
    assert!(team.claude.asked[1].contains("Oulu, Bulutlu"), "{}", team.claude.asked[1]);
    assert_eq!(report.way[0], "find \"Hava Durumu\" \"Oulu\"");
}

/// Our app on the phone, which says this about everybody it is asked for, and how often it was asked.
fn contacts(answer: Result<&'static str, &'static str>) -> (mpsc::UnboundedSender<Errand>, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let (hands, mut errands) = mpsc::unbounded_channel::<Errand>();
    let times = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let asked = times.clone();
    tokio::spawn(async move {
        while let Some(errand) = errands.recv().await {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            // as long as the owner takes to say whom he means
            tokio::time::sleep(Duration::from_secs(20)).await;
            let _ = errand.reply.send(answer.map(str::to_owned).map_err(str::to_owned));
        }
    });
    (hands, times)
}

/// He was heard wrongly, and his phone knows whom he means.
#[tokio::test(start_paused = true)]
async fn a_person_is_called_as_the_contacts_of_the_phone_call_him() {
    let (world, (hands, times)) = (world(), contacts(Ok("Baran")));
    let mut team = Team::new(&["find \"WhatsApp\" \"{Varan}\"", "tap \"{Varan}\"", "done \"Açık.\""], &["harmless"]);
    let report = carry_out_on(&mut world.phone(&Fate::new(&[])), "Varan'ı aç", Vec::new(), Some(hands), &mut team).await;
    assert_eq!((report.thoughts, world.page().as_str(), times.load(std::sync::atomic::Ordering::SeqCst)), (1, "baran", 1));
    // what is learned from it asks the phone anew the next time
    assert!(report.way[0].contains("{Varan}"), "{:?}", report.way);
}

#[tokio::test(start_paused = true)]
async fn nobody_is_taken_whom_the_owner_did_not_mean() {
    for why in ["nobodyOfThem", "tooMany", "unanswered", "something nobody has thought of"] {
        let (world, (hands, _)) = (world(), contacts(Err(why)));
        let before = world.page();
        let mut team = Team::new(&["find \"WhatsApp\" \"{Varan}\"", "tap \"{Varan}\""], &["harmless"]);
        team.claude.then(&["fail \"Kimi aradığını anlayamadım.\""]);
        let report = carry_out_on(&mut world.phone(&Fate::new(&[])), "Varan'ı aç", Vec::new(), Some(hands), &mut team).await;
        assert!(team.claude.asked[1].contains("end with fail") && matches!(report.outcome, Outcome::Failed(_)), "{}", team.claude.asked[1]);
        assert_eq!(world.page(), before);
    }
}

/// No contacts may be read, nobody is called like that, or the app is older than this: he is looked for as he was heard.
#[tokio::test(start_paused = true)]
async fn without_the_contacts_the_name_stays_as_it_was_heard() {
    for hands in [Some(contacts(Err("unknown")).0), Some(contacts(Err("notAllowed")).0), Some(contacts(Err(freefall::core::order::OLD_APP)).0), Some(contacts(Err(freefall::core::order::NO_APP)).0), None] {
        let world = world();
        let mut team = Team::new(&["find \"WhatsApp\" \"{Baran}\"", "tap \"{Baran}\"", "done \"Açık.\""], &["harmless"]);
        let report = carry_out_on(&mut world.phone(&Fate::new(&[])), "Baran'ı aç", Vec::new(), hands, &mut team).await;
        assert_eq!((report.thoughts, world.page().as_str()), (1, "baran"));
    }
}

/// Nobody goes on with a name the phone says nothing about, and braces never get onto a page.
#[tokio::test(start_paused = true)]
async fn a_phone_that_does_not_say_who_is_no_yes() {
    let (hands, mut errands) = mpsc::unbounded_channel::<Errand>();
    tokio::spawn(async move {
        let mut kept = Vec::new();
        while let Some(errand) = errands.recv().await {
            kept.push(errand);
        }
    });
    let (world, start) = (world(), tokio::time::Instant::now());
    let mut team = Team::new(&["find \"WhatsApp\" \"{ Baran }\"", "tap \"{Baran}\""], &["harmless"]);
    team.claude.then(&["fail \"Kimi aradığını anlayamadım.\""]);
    carry_out_on(&mut world.phone(&Fate::new(&[])), "Baran'ı aç", Vec::new(), Some(hands), &mut team).await;
    assert!(team.claude.asked[1].contains("did not say whom") && start.elapsed() < Duration::from_secs(60), "{}", team.claude.asked[1]);
    let (hands, _) = contacts(Ok("Baran"));
    let report = carry_out_on(&mut world.phone(&Fate::new(&[])), "Baran'ı aç", Vec::new(), Some(hands), &mut Team::new(&["find \"WhatsApp\" \"{ Varan }\"", "tap \"{ Varan }\"", "done \"Açık.\""], &["harmless"])).await;
    assert_eq!((report.thoughts, world.page().as_str()), (1, "baran"));
}

/// A number that stands on the page as plain text is cut out of the list, so no picture of that page may go to the model
/// either. A code the owner asked for himself, and an ordinary page, may be looked at.
#[tokio::test(start_paused = true)]
async fn no_picture_of_a_page_with_a_hidden_number() {
    let cases = [
        ("IBAN: FI21 1234 5600 0007 85", "Sayfaya bak", false),
        ("Kart 4242 4242 4242 4242", "Sayfaya bak", false),
        ("Doğrulama kodunuz 482913", "Sayfaya bak", false),
        ("Doğrulama kodunuz 482913", "Son gelen kodu söyle", true),
        ("Fiyat 1.250,00 TL, 24.12.2026, telefon 0532 123 45 67", "Sayfaya bak", true),
    ];
    for (line, said, is_given) in cases {
        let scene = format!("== fi.pano Pano\n# sayfa\ntitle Hesap\ntext {line}\n");
        let world = World::staged(Scene::read(&scene), &[], &[("fi.pano", &["sayfa"])], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
        let mut team = Team::new(&["picture"], &["harmless"]);
        team.claude.then(&["done \"Baktım.\""]);
        carry_out(&world, said, Vec::new(), &mut team).await;
        assert_eq!(team.claude.pictures, [false, is_given], "{line}");
        assert_eq!(team.claude.asked[1].contains("was hidden in the list of this page"), !is_given, "{}", team.claude.asked[1]);
    }
}

/// WhatsApp was opened while he was still speaking, and whoever thinks was asked about the page before that.
#[tokio::test(start_paused = true)]
async fn what_was_meant_on_the_page_before_is_not_pressed_behind_the_app() {
    let scene = "== net.whatsapp.WhatsApp WhatsApp\n# liste\ntitle Sohbetler\nbutton Baran -> baran\n# baran\nback Geri\ntitle Baran\n== fi.pano Pano\n# pano\ntitle Pano\nbutton Yenile\nbutton Ekle -> !eklendi\n";
    let world = World::staged(Scene::read(scene), &[], &[("fi.pano", &["pano"])], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let (whatsapp, fate) = ("net.whatsapp.WhatsApp", Fate::new(&[]));
    let mut phone = world.phone(&fate);
    let left = read(&phone, "", &Screen::default()).await.expect("a page");
    phone.go_to(whatsapp, None).await.expect("it opens");
    let mut team = Team::new(&["tap 3"], &["asked"]);
    team.claude.then(&["tap \"Baran\"", "done \"Açık.\""]);
    let report = carry_out_from(Start::Left(left.clone(), whatsapp.into()), &mut phone, "WhatsApp'ta Baran'ı göster", Vec::new(), None, &mut team).await;
    // the first question was asked before this began
    assert!(team.claude.asked[0].contains("tap 3: item 3 is gone") && team.claude.asked[0].contains("button \"Baran\""), "{}", team.claude.asked[0]);
    assert_eq!((world.facts(), report.outcome, world.page().as_str()), (Vec::<String>::new(), Outcome::Done("Açık.".into()), "baran"));

    // most often it opens the app, which is there already, and presses in the same breath
    phone.go_to("fi.pano", None).await.expect("it opens");
    phone.go_to(whatsapp, None).await.expect("it opens");
    let mut team = Team::new(&["open \"WhatsApp\"", "tap \"Baran\"", "done \"Açık.\""], &["asked"]);
    let report = carry_out_from(Start::Left(left, whatsapp.into()), &mut phone, "WhatsApp'ta Baran'ı göster", Vec::new(), None, &mut team).await;
    assert_eq!((team.claude.asked.len(), report.way.len(), world.page().as_str()), (0, 3, "baran"));
}

/// He presses the button of the phone once more to end the sentence, and that brings our app in front of the one that was opened for it. What he
/// names stands on both pages.
#[tokio::test(start_paused = true)]
async fn nothing_is_done_in_our_own_app_after_it_has_covered_the_one_that_was_opened() {
    let whatsapp = "net.whatsapp.WhatsApp";
    let scene = "== net.whatsapp.WhatsApp WhatsApp\n# liste\ntitle Sohbetler\nbutton Devam -> !devam\n== fi.pano Pano\n# pano\ntitle Pano\n\
                 == dev.freefall.app Freefall\n# ours\ntitle Freefall\nfield Yaz\nswitch Ses = 0 -> set Ses = 1\nbutton Devam -> !ours\n";
    let cases: [&'static [&'static str]; 5] = [&["tap \"Devam\""], &["hold \"Devam\""], &["type \"Yaz\" \"selam\""], &["set \"Ses\" 1"], &["enter"]];
    for lines in cases {
        let world = World::staged(Scene::read(scene), &[], &[("fi.pano", &["pano"])], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
        let fate = Fate::new(&[]);
        let mut phone = world.phone(&fate);
        let his = read(&phone, "", &Screen::default()).await.expect("a page");
        phone.go_to(whatsapp, None).await.expect("it opens");
        phone.go_to(OWN, None).await.expect("it opens");
        let ours = read(&phone, "", &Screen::default()).await.expect("a page");
        let mut team = Team::new(lines, &["harmless"]);
        team.claude.then(&["fail \"Olmadı.\""]);
        carry_out_from(Start::Left(his, whatsapp.into()), &mut phone, "WhatsApp'ta Devam'a bas", Vec::new(), None, &mut team).await;
        // the first question was asked before this began
        let told = &team.claude.asked[0];
        assert!(told.contains("only he presses here"), "{lines:?}: {told}");
        let after = read(&phone, "", &Screen::default()).await.expect("a page");
        assert!(world.facts().is_empty() && reads_the_same(&ours, &after), "{lines:?}: {:?}", world.facts());
    }
}

/// The app that was sent for is read before it is in front, and something else came in its place. A finger would land on that.
#[tokio::test(start_paused = true)]
async fn a_finger_that_does_not_reach_the_app_is_told_and_does_not_end_the_request() {
    let scene = "== fi.pano Pano\n# pano\ntitle Pano\nbutton Devam -> !devam\n";
    let world = World::staged(Scene::read(scene), &[], &[("fi.pano", &["pano"])], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    world.cover();
    let mut team = Team::new(&["hold \"Devam\""], &["harmless"]);
    team.claude.then(&["fail \"Olmadı.\""]);
    let report = carry_out(&world, "Bas şuna", Vec::new(), &mut team).await;
    assert!(team.claude.asked[1].contains("the phone could not do that"), "{}", team.claude.asked[1]);
    assert_eq!((world.facts(), report.outcome), (Vec::<String>::new(), Outcome::Failed("Olmadı.".into())));
}

/// "Baran'a gir" names a row that he sees. If the app was only just opened for him he sees none, and somebody has to think.
#[tokio::test(start_paused = true)]
async fn what_he_names_is_not_looked_for_in_an_app_that_he_has_not_seen() {
    for (start, thoughts) in [(Start::Blank, 0), (Start::Opened(None), 1)] {
        let world = world();
        let fate = Fate::new(&[]);
        let mut phone = world.phone(&fate);
        phone.go_to("net.whatsapp.WhatsApp", None).await.expect("it opens");
        let mut team = Team::new(&["done \"Açık.\""], &["harmless"]);
        let report = carry_out_from(start, &mut phone, "Baran'a gir", Vec::new(), None, &mut team).await;
        assert_eq!(report.thoughts, thoughts);
    }
}
