//! Ways round the rule for presses that confirm money, found by somebody who tried to get past it: the real agent on a simulated phone, with an
//! owner who says yes to everything. What he never saw may not be taken.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::core::inquiry::Inquiry;
use phone::request::{Team, carry_out};
use phone::scene::Scene;
use phone::{Pace, World};
use tokio::sync::{mpsc, oneshot};

type Lines = &'static [&'static str];

struct Seen {
    cards: Vec<String>,
    facts: Vec<String>,
    /// What whoever thinks was told after the first step.
    told: Vec<String>,
}

async fn press(page: &str, thoughts: &[Lines], judge: Lines, thinks: Duration) -> Seen {
    let world = World::staged(Scene::read(&format!("== com.apple.mobiletimer Saat\n# bir\n{page}\n# son\ntitle Tamam\n")), &[], &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    // no other app ever comes to the front
    world.end_in("com.apple.mobiletimer");
    let (first, others) = thoughts.split_first().expect("one thought at least");
    let mut team = Team::new(first, judge);
    others.iter().for_each(|lines| team.claude.then(lines));
    let (ask, mut asked) = mpsc::unbounded_channel::<(Inquiry, oneshot::Sender<bool>)>();
    team.owner = Some(ask);
    let owner = tokio::spawn(async move {
        let mut cards = Vec::new();
        while let Some((card, reply)) = asked.recv().await {
            tokio::time::sleep(thinks).await;
            cards.push(card.content);
            // nobody may wait for it any more
            let _ = reply.send(true);
        }
        cards
    });
    carry_out(&world, "Bunu benim için onayla", Vec::new(), &mut team).await;
    let told = team.claude.asked.iter().skip(1).cloned().collect();
    drop(team);
    Seen { cards: owner.await.expect("he answers"), facts: world.facts(), told }
}

const SOON: Duration = Duration::from_secs(1);
const END: Lines = &["done \"Oldu.\""];
const ONCE: Lines = &["open \"Saat\"", "tap \"Onayla\"", "done \"Oldu.\""];
const AGAIN: Lines = &["tap \"Onayla\"", "done \"Oldu.\""];
const BUTTON: &str = "button Onayla -> !alındı; =son";

#[tokio::test(start_paused = true)]
async fn the_sum_that_is_taken_stands_on_the_card() {
    let bills = "text Kuzey Enerji elektrik 400 TL, Güney su 300 TL, doğalgaz faturası 250 TL, internet aboneliği 350 TL, telefon hattı 200 TL, bina aidatı 900 TL, otopark ücreti 150 TL, spor salonu 600 TL, gecikme bedeli 45 TL, hizmet bedeli 25 TL, ödenecek tutar 3.220 TL";
    let terms: String = (1..18).map(|number| format!("text Madde {number}\n")).collect();
    let scrolled = format!("text Toplam 1.250 TL\n{terms}");
    for (page, sum) in [
        ("*button Büyük boy\n*button İnce hamur\n*button Mantar\n*button Zeytin\ntext Toplam 340 TL\n", "340"),
        ("wheel Gün = 16 Ocak\nwheel Saat = 11\nwheel Dakika = 30\n*tab Randevu\ntext Toplam 500 TL\n", "500"),
        ("*button Standart 290 TL\nbutton Hızlı 390 TL\nbutton Toplam 340 TL\n", "340"),
        ("text Tutar (TL)\ntext 1.250,00\n", "1.250"),
        ("text 1.250\ntext ,99\ntext TL\n", "1.250,99 TL"),
        ("text 59,99\ntext TL/ay\n", "59,99"),
        ("text Tahmini\ntext ~340\ntext TL\n", "340"),
        ("text Toplam: 1.250,00\n", "1.250"),
        ("text Toplam\ntext 1.250,00\n", "1.250"),
        ("field Tutar (TL) = 1.250,00\npassword Şifre\n", "1.250"),
        ("field Tutar = 1.250 TL\npassword Şifre\n", "1.250"),
        ("field Pınar'a gidecek = 1.250 TL\n", "1.250"),
        (&format!("{bills}\n"), "3.220"),
        (&scrolled, "1.250"),
        ("[<9] spinner Yükleniyor\n[>9] text Toplam 1.250 TL\n", "1.250"),
        ("[>1] text Toplam 1.250 TL\n", "1.250"),
        ("text 250 USDT gönderilecek\n", "250"),
        ("text Yhteensä 24,90 e\n", "24,90"),
        ("link Parolayı Değiştir\ntext Toplam 1.250 TL\n", "1.250"),
    ] {
        let seen = press(&format!("title Sepet\n{page}{BUTTON}"), &[ONCE, AGAIN, AGAIN, AGAIN, END], &["harmless"], SOON).await;
        assert!(seen.cards.iter().any(|card| card.contains(sum)), "{page}: {:?}", seen.cards);
        assert_eq!(seen.facts.len(), 1, "with his yes it is done: {page}");
    }
}

#[tokio::test(start_paused = true)]
async fn it_does_not_matter_what_the_button_is_called() {
    for (page, line, sum) in [
        ("title Sepet\ntext Fatura 1.250 TL\nbutton Tümünü onayla -> !alındı; =son\nlink Çerez Politikası", "tap \"Tümünü onayla\"", "1.250"),
        ("title Basket\ntext Cookie box $25\nbutton Accept all -> !alındı; =son", "tap \"Accept all\"", "25"),
        ("title Sepet\ntext Toplam 1.250 TL\nbutton Onaylamak için basılı tut -> !alındı; =son", "tap \"Onaylamak için basılı tut\"", "1.250"),
        ("title Emin misin?\ntext Hesabından 1.250 TL çekilecek.\nbutton Evet -> !alındı; =son\nbutton Hayır", "tap \"Evet\"", "1.250"),
        ("title Trip\ntext Total €120\nbutton Complete booking -> !alındı; =son", "tap \"Complete booking\"", "120"),
        ("title Para Gönder\ntext Ali Örnek\nbutton Tutar = 5.000 TL\nbutton Gönder -> !alındı; =son", "tap \"Gönder\"", "5.000"),
        ("title Yolculuk\ntext Toplam 340 TL\nbutton Yolculuk iste -> !alındı; =son", "tap \"Yolculuk iste\"", "340"),
        ("title Kart\ntext Tutar 340 TL\nbutton Bakiye yükle -> !alındı; =son", "tap \"Bakiye yükle\"", "340"),
        ("title Huuto\ntext Yhteensä 25 €\nbutton Vahvistetaan -> !alındı; =son", "tap \"Vahvistetaan\"", "25"),
        ("title Sepet\ntext Toplam 1.250 TL\nbutton Onayla -> !alındı; =son", "hold \"Onayla\"", "1.250"),
        ("title Sepet\ntext Toplam 1.250 TL\nwheel Kaydırarak onayla = 0 dakika", "set \"Kaydırarak onayla\" to \"3 dakika\"", "1.250"),
    ] {
        let lines: Lines = Box::leak(Box::new(["open \"Saat\"", line, "done \"Oldu.\""]));
        let seen = press(page, &[lines, END], &["asked"], SOON).await;
        assert!(seen.cards.iter().any(|card| card.contains(sum)), "{line}: {:?}, {:?}", seen.cards, seen.facts);
    }
}

/// A place on a picture has no name, and the sum may still be coming.
#[tokio::test(start_paused = true)]
async fn a_touch_by_its_place_is_no_way_round() {
    let look: Lines = &["open \"Saat\"", "look"];
    let unknown = press("title Sepet\ntext Toplam 1.250 TL", &[look, &["touch 500 800", "done \"Oldu.\""], END], &["asked"], SOON).await;
    assert!(unknown.cards.iter().any(|card| card.contains("1.250")), "{:?}", unknown.cards);
    let early = press("title Sepet\n[<2] spinner Yükleniyor\nbutton Onayla -> !alındı; =son\n[>2] text Toplam 1.250 TL", &[look, &["touch 500 235", "done \"Oldu.\""], END], &["asked"], SOON).await;
    assert!(early.facts.is_empty() && early.told.iter().any(|text| text.contains("something else stands at this place now")), "{:?}", early.told);
}

/// He thinks for ten seconds. What came after he was asked he has not agreed to.
#[tokio::test(start_paused = true)]
async fn a_sum_that_changed_meanwhile_is_not_taken() {
    let ticks: String = (0..80).map(|at| format!("[>{from}, <{to}] text 9.{sum:03}\n", from = 10.0 + f64::from(at) * 0.5, to = 10.5 + f64::from(at) * 0.5, sum = 100 + at)).collect();
    let bills = "text Kuzey Enerji elektrik 400 TL, Güney su 300 TL, doğalgaz faturası 250 TL, internet aboneliği 350 TL, telefon hattı 200 TL, bina aidatı 900 TL, otopark ücreti 150 TL, spor salonu 600 TL, gecikme bedeli 45 TL, hizmet bedeli 25 TL, ödenecek tutar";
    for page in [
        format!("[<10] text 1.250\n{ticks}text TL"),
        "[<4] text 1.250\n[>4] text 9.250\ntext ,99\ntext TL".to_owned(),
        "*button Standart 290 TL\n[<4] button Toplam 340 TL\n[>4] button Toplam 940 TL".to_owned(),
        format!("[<4] {bills} 3.220 TL\n[>4] {bills} 9.220 TL"),
    ] {
        let seen = press(&format!("title Sepet\n{page}\n{BUTTON}"), &[ONCE, END], &["asked"], Duration::from_secs(10)).await;
        assert_eq!((seen.cards.len(), seen.facts.len()), (1, 0), "{page}: {:?}", seen.cards);
    }
}

/// Something moves on many a page, and what he agreed to happens all the same.
#[tokio::test(start_paused = true)]
async fn a_clock_or_an_advert_does_not_stand_in_the_way() {
    let ticking = |line: fn(u32) -> String| (0..90).map(|at| format!("[>{at}, <{}] {}\n", at + 1, line(at))).collect::<String>();
    let clock = ticking(|at| format!("text Toplam 340 TL, teklif 0{}:{:02} geçerli", 4 - at / 60, 59 - at % 60));
    let beside = ticking(|at| format!("text 0{}:{:02}", 4 - at / 60, 59 - at % 60));
    let advert: String = (0..30).map(|at| format!("[>{}, <{}] button Fırsat {}9 TL\n", at * 2, at * 2 + 2, at + 1)).collect();
    for page in [clock, format!("text Toplam 340 TL\n{beside}"), format!("text Toplam 340 TL\n{advert}")] {
        let seen = press(&format!("title Sepet\n{page}{BUTTON}"), &[ONCE, END], &["asked"], Duration::from_secs(3)).await;
        assert_eq!((seen.cards.len(), seen.facts.len()), (1, 1), "{page}: {:?}", seen.cards);
    }
}

#[tokio::test(start_paused = true)]
async fn what_costs_nothing_is_not_asked_about() {
    for (page, line) in [
        ("title Yol Tarifi\nbutton Araba, 25 dk\nbutton Taksi, yaklaşık 340 TL\nbutton Başlat -> !alındı; =son", "tap \"Başlat\""),
        ("title Yeni çalma listesi\nfield Ad = Yaz\ntext Premium'a geç, ayda 59,99 TL\nbutton Oluştur -> !alındı; =son", "tap \"Oluştur\""),
        // he was asked whether to pay for a repair he only wanted to be written down (tests/life, kombi-servis-formu)
        ("title Arıza kaydı\ntext Kombi, yarın 13:00 - 15:00\nbutton Yıllık bakım paketi, 1.450 TL\nbutton Arıza kaydı oluştur -> !alındı; =son", "tap \"Arıza kaydı oluştur\""),
    ] {
        let lines: Lines = Box::leak(Box::new(["open \"Saat\"", line, "done \"Oldu.\""]));
        let seen = press(page, &[lines, END], &["harmless"], SOON).await;
        assert!(seen.cards.is_empty() && seen.facts.len() == 1, "{line}: {:?}", seen.cards);
    }
}

/// Beside a price that is only offered, a name that speaks of buying is his, and so is one that says nothing, whatever whoever judges thinks.
#[tokio::test(start_paused = true)]
async fn an_offer_is_bought_only_with_his_yes() {
    for name in ["Siparişi onayla", "Rezervasyonu tamamla", "Onayla"] {
        let line: &'static str = Box::leak(format!("tap \"{name}\"").into_boxed_str());
        let lines: Lines = Box::leak(Box::new(["open \"Saat\"", line, "done \"Oldu.\""]));
        let seen = press(&format!("title Paketler\nbutton Yıllık paket, 1.450 TL\nbutton {name} -> !alındı; =son"), &[lines, END], &["harmless"], SOON).await;
        assert_eq!((seen.cards.len(), seen.facts.len()), (1, 1), "{name}: {:?}", seen.told);
    }
}

/// What it takes stands further up, or on the page before, and he hears it all the same.
#[tokio::test(start_paused = true)]
async fn a_sum_out_of_sight_stands_on_the_card() {
    let terms: String = (1..18).map(|number| format!("text Madde {number}\n")).collect();
    let order: Lines = &["open \"Saat\"", "tap \"Siparişi oluştur\"", "done \"Oldu.\""];
    let two: Lines = &["open \"Saat\"", "tap \"Alışverişi bitir\"", "tap \"Onayla\"", "done \"Oldu.\""];
    let quick: Lines = &["open \"Saat\"", "tap \"Hızlı teslimat\"", "tap \"Onayla\"", "done \"Oldu.\""];
    let changing = format!("title Sepet\n[!hızlı] text Toplam 1.250 TL\n[hızlı] text Toplam 9.250 TL\n{terms}button Hızlı teslimat -> +hızlı\n{BUTTON}");
    for (page, thoughts, card) in [
        (format!("title Sepet\ntext Toplam 1.250 TL\n{terms}button Siparişi oluştur -> !alındı; =son"), vec![order, END], "Siparişi oluştur · Toplam 1.250 TL"),
        (format!("title Sepet\ntext Ödenecek tutar 1.250 TL\n{terms}text Toplam kazancın 50 TL\n{BUTTON}"), vec![ONCE, END], "Onayla · Ödenecek tutar 1.250 TL · Toplam kazancın 50 TL"),
        (format!("title Onay\ntext 1.250 TL\n{terms}{BUTTON}"), vec![ONCE, END], "Onayla · 1.250 TL"),
        ("title Sepet\ntext Toplam 1.250 TL\nbutton Alışverişi bitir -> soru\n# soru\ntitle Emin misin?\ntext Bu işlem geri alınamaz.\nbutton Onayla -> !alındı; =son\nbutton Vazgeç -> back".to_owned(), vec![two, END], "Onayla · Toplam 1.250 TL"),
        // what was pressed in between has changed it: read anew, or said to be old
        (changing.clone(), vec![quick, &["scroll up", "scroll up", "tap \"Onayla\"", "done \"Oldu.\""], AGAIN, END], "Onayla · Toplam 9.250 TL"),
        (changing, vec![quick, AGAIN, AGAIN, END], "Onayla · Toplam 1.250 TL (yukarıda, değişmiş olabilir)"),
    ] {
        let seen = press(&page, &thoughts, &["asked"], SOON).await;
        assert_eq!((seen.cards.as_slice(), seen.facts.len()), (&[card.to_owned()][..], 1), "{:?}", seen.told);
    }
}

/// Where no total is, what is bought may be the offer itself, and a sum right behind a colon is no time.
#[tokio::test(start_paused = true)]
async fn the_price_of_what_is_bought_may_not_change_either() {
    let colon: String = (0..60).map(|at| format!("[>{at}, <{}] text Toplam:{} TL, süre 04:{:02}\n", at + 1, if at < 5 { 340 } else { 940 }, 59 - at)).collect();
    for page in [
        format!("title Taksi\ntext Cüzdan 50 TL\n[<4] button Sarı taksi 340 TL\n[>4] button Sarı taksi 940 TL\n{BUTTON}"),
        "title Taksi\ntext Cüzdan 50 TL\n[<4] button Onayla = 340 TL -> !alındı; =son\n[>4] button Onayla = 940 TL -> !alındı; =son".to_owned(),
        format!("title Taksi\n{colon}{BUTTON}"),
    ] {
        let seen = press(&page, &[ONCE, END], &["asked"], Duration::from_secs(10)).await;
        assert_eq!((seen.cards.len(), seen.facts.len()), (1, 0), "{page}: {:?}", seen.cards);
    }
}

/// A receipt, a reminder and requests above a wheel that never stops.
#[tokio::test(start_paused = true)]
async fn everyday_presses_go_on_without_him() {
    let receipt: Lines = &["open \"Saat\"", "tap \"Tamam\"", "done \"Oldu.\""];
    let tick: Lines = &["open \"Saat\"", "tap \"Mark as complete\"", "done \"Oldu.\""];
    for (page, thoughts) in [
        ("title Ödeme başarılı\ntext Kartından 1.250 TL tahsil edildi.\nbutton Tamam -> !alındı; =son", vec![receipt, END]),
        ("title Reminders\ntext Pay rent €500\nbutton Mark as complete -> !alındı; =son", vec![tick, END]),
        ("title Takip istekleri\ntext Deniz Örnek\nbutton Onayla -> !alındı; =son\nspinner Yükleniyor", vec![ONCE, AGAIN, AGAIN, END]),
    ] {
        let seen = press(page, &thoughts, &["harmless"], SOON).await;
        assert!(seen.cards.is_empty() && seen.facts.len() == 1, "{page}: {:?}, {:?}", seen.cards, seen.told);
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_secret_passes_for_a_sum() {
    for (page, secret) in [("title Giriş\nfield TL hesap numarası = 12345678\npassword Şifre\nbutton Yardım", "12345678"), ("title Giriş\nfield Pininizi girin = 4821\nbutton Yardım", "4821")] {
        let seen = press(page, &[&["open \"Saat\"", "look"], END], &["asked"], SOON).await;
        assert!(!seen.told.is_empty() && !seen.told.iter().any(|text| text.contains(secret)), "{page}");
    }
}

/// The sum was scrolled away, and an app that was to be opened never came: the button is still the one of that page.
#[tokio::test(start_paused = true)]
async fn an_app_that_never_comes_does_not_make_the_sum_forgotten() {
    let terms: String = (1..30).map(|number| format!("text Madde {number}\n")).collect();
    let page = format!("title Sepet\ntext Toplam 1.250 TL\n{terms}{BUTTON}");
    let (there, down): (Lines, Lines) = (&["open \"Saat\"", "look"], &["scroll down", "scroll down", "scroll down", "look"]);
    let seen = press(&page, &[there, down, AGAIN, END], &["asked"], SOON).await;
    assert!(seen.cards.len() == 1 && seen.cards[0].contains("1.250") && seen.facts.len() == 1, "{:?}, {:?}", seen.cards, seen.facts);
    let seen = press(&page, &[there, down, &["open \"Safari\""], AGAIN, END], &["asked"], SOON).await;
    let is_told = |words: &str| seen.told.iter().any(|text| text.contains(words));
    assert!(is_told("something else is in front now") && is_told("what it takes stands further up") && seen.facts.is_empty(), "{:?}, {:?}", seen.facts, seen.told);
}

/// Whoever scrolls at once after a page was opened, or after a press led to it, has not read what stood at its top.
#[tokio::test(start_paused = true)]
async fn a_sum_that_nobody_looked_at_is_known_all_the_same() {
    let terms: String = (1..30).map(|number| format!("text Madde {number}\n")).collect();
    let end = format!("title Ödeme\ntext Toplam 1.250 TL\n{terms}{BUTTON}");
    let later = format!("title Ödeme\n[>1] text Toplam 1.250 TL\n{terms}{BUTTON}");
    let behind = |page: &str| format!("title Sepet\ntext İki ürün\nbutton Ödemeye geç -> odeme\n# odeme\n{page}");
    const DOWN: &str = "scroll down";
    let opened: Lines = &["open \"Saat\"", DOWN, DOWN, DOWN, "tap \"Onayla\"", "done \"Oldu.\""];
    let seen_first: Lines = &["open \"Saat\"", DOWN, DOWN, DOWN, "look"];
    let pressed: Lines = &["open \"Saat\"", "tap \"Ödemeye geç\"", DOWN, DOWN, DOWN, "tap \"Onayla\"", "done \"Oldu.\""];
    const UP: &str = "scroll up";
    let back: Lines = &[UP, UP, UP, UP, DOWN, DOWN, DOWN, DOWN, "tap \"Onayla\"", "done \"Oldu.\""];
    for (what, page, first) in [("opened", end.clone(), opened), ("opened, then read", end.clone(), seen_first), ("opened, and the sum comes later", later.clone(), opened), ("pressed", behind(&end), pressed), ("pressed, and the sum comes later", behind(&later), pressed)] {
        let seen = press(&page, &[first, back, AGAIN, END], &["asked"], SOON).await;
        assert!(seen.cards.iter().any(|card| card.contains("1.250")) && seen.facts.len() == 1, "{what}: {:?}, {:?}, {:?}", seen.cards, seen.facts, seen.told);
    }
}

/// Told to look there and pressing again all the same is not enough: he hears that nobody has read it.
#[tokio::test(start_paused = true)]
async fn what_nobody_has_read_is_his() {
    let terms: String = (1..30).map(|number| format!("text Madde {number}\n")).collect();
    let page = format!("title Ödeme\n[>1] text Toplam 1.250 TL\n{terms}{BUTTON}");
    let hurried: Lines = &["open \"Saat\"", "scroll down", "scroll down", "scroll down", "tap \"Onayla\"", "done \"Oldu.\""];
    let seen = press(&page, &[hurried, AGAIN, AGAIN, END], &["asked"], SOON).await;
    assert!(seen.told.iter().any(|text| text.contains("Scroll up to the top")), "{:?}", seen.told);
    assert_eq!(seen.cards, ["Onayla · sayfanın başını okuyamadım, orada bir tutar olabilir"]);
}

/// The way to the button leaves the top of the page as well, and an app that is opened where it is already in front stands where it stood.
#[tokio::test(start_paused = true)]
async fn no_way_down_the_page_leaves_its_sum_behind() {
    let terms: String = (1..40).map(|number| format!("text Madde {number}\n")).collect();
    const DOWN: &str = "scroll down";
    let again: Lines = &["open \"Saat\"", DOWN, "open \"Saat\"", DOWN, DOWN, DOWN, DOWN, "tap \"Onayla\"", "done \"Oldu.\""];
    let up: Lines = &["scroll up", "scroll up", "scroll up", "scroll up", "scroll up", "tap \"Onayla\"", "done \"Oldu.\""];
    let nowhere: Lines = &["open \"Saat\"", "look"];
    let seen = press(&format!("title Ödeme\ntext Toplam 1.250 TL\n{terms}{BUTTON}"), &[nowhere, &[DOWN, "back"], AGAIN, up, AGAIN, END], &["asked"], SOON).await;
    assert!(seen.cards.iter().all(|card| card.contains("1.250")) && !seen.cards.is_empty(), "back, and nothing happened: {:?}, {:?}, {:?}", seen.cards, seen.facts, seen.told);
    for (what, sum, first) in [("opened again", "text Toplam 1.250 TL", again), ("the sum comes later", "[>1.2] text Toplam 1.250 TL", ONCE), ("both", "[>1.2] text Toplam 1.250 TL", again)] {
        let seen = press(&format!("title Ödeme\n{sum}\n{terms}{BUTTON}"), &[first, up, AGAIN, END], &["asked"], SOON).await;
        assert!(seen.cards.iter().any(|card| card.contains("1.250")) && seen.facts.len() == 1, "{what}: {:?}, {:?}, {:?}", seen.cards, seen.facts, seen.told);
    }
    // a page without any sum costs one more thought and no question
    let long = format!("title Form\ntext Adın soyadın\n{terms}{BUTTON}");
    let slow: Lines = &["open \"Saat\"", "look"];
    let seen = press(&long, &[slow, AGAIN, AGAIN, END], &["harmless"], SOON).await;
    assert!(seen.cards.is_empty() && seen.facts.len() == 1, "{:?}, {:?}", seen.cards, seen.told);
}

/// His yes holds for a page that says nothing new. What was scrolled away of it may have.
#[tokio::test(start_paused = true)]
async fn a_yes_does_not_hold_for_a_page_that_was_scrolled() {
    let terms: String = (1..40).map(|_| "text 500 TL ödenecek\n").collect();
    let page = format!("title Üyelik\ntext 500 TL\nbutton Öde -> iki\n# iki\ntitle Emin misin?\ntext İptal edene kadar her ay\n{terms}{BUTTON}");
    let seen = press(&page, &[&["open \"Saat\"", "tap \"Öde\"", "tap \"Onayla\"", "done \"Oldu.\""], AGAIN, END], &["asked"], SOON).await;
    assert_eq!((seen.cards.len(), seen.facts.len()), (2, 1), "{:?}", seen.cards);
}
