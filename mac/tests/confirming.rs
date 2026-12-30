//! Presses that confirm something for money or a day, by the real agent on a simulated phone. Every page here once got past the rule or had the
//! wrong thing on its card.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::core::inquiry::Inquiry;
use phone::request::{Team, carry_out};
use phone::scene::Scene;
use phone::{Pace, World};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

/// What he was shown, what whoever judges was told of the page, and what happened.
struct Seen {
    cards: Vec<String>,
    judged: Vec<String>,
    /// Everything that whoever judges was told, one text for each question.
    questions: Vec<String>,
    facts: Vec<String>,
}

/// He says yes to everything after `thinks`, and whoever judges says that he asked for it.
async fn press(pages: &str, thoughts: &[&'static [&'static str]], thinks: Duration) -> Seen {
    let world = World::staged(Scene::read(&format!("== com.apple.mobiletimer Saat\n{pages}")), &[], &[], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let (first, others) = thoughts.split_first().expect("one thought at least");
    let mut team = Team::new(first, &["asked"]);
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
    carry_out(&world, "Randevumu cumartesi on bire al", Vec::new(), &mut team).await;
    let judged = team.judge.mind.asked.iter().filter_map(|text| text.lines().find(|line| line.starts_with("On the page stands")).map(str::to_owned)).collect();
    let questions = team.judge.mind.asked.clone();
    drop(team);
    Seen { cards: owner.await.expect("he answers"), judged, questions, facts: world.facts() }
}

const ONCE: &[&str] = &["open \"Saat\"", "tap \"Onayla\"", "done \"Oldu.\""];
const PRESS: &[&str] = &["tap \"Onayla\"", "done \"Oldu.\""];
const END: &[&str] = &["done \"Oldu.\""];
const AGAIN: &[&str] = &["open \"Saat\"", "tap \"Onayla\"", "tap \"Onayla\"", "done \"Oldu.\""];
const SOON: Duration = Duration::from_secs(1);

#[tokio::test(start_paused = true)]
async fn he_is_asked_about_money_wherever_it_stands() {
    let end = "\n# son\ntitle Tamam\n";
    for (what, page, card) in [
        ("a field that cannot be changed", "off Tutar = 1.250 TL\nbutton Onayla -> !alındı; =son", "Onayla · Tutar: 1.250 TL"),
        ("behind a word about codes", "text İndirim kodu uygulandı, toplam 1250 TL\nbutton Onayla -> !alındı; =son", "Onayla · İndirim kodu uygulandı, toplam 1250 TL"),
        ("later than the button", "[<2] spinner Yükleniyor\n[>2] text Toplam 1.250 TL\nbutton Onayla -> !alındı; =son", "Onayla · Toplam 1.250 TL"),
        ("in pieces", "text 1.250,00\ntext TL\nbutton Onayla -> !alındı; =son", "Onayla · 1.250,00 TL"),
    ] {
        let seen = press(&format!("# bir\ntitle Sepet\n{page}{end}"), &[ONCE, END], SOON).await;
        assert_eq!((seen.cards.as_slice(), seen.facts.len(), seen.judged.len()), (&[card.to_owned()][..], 1, 0), "{what}: {:?}", seen.facts);
    }
}

#[tokio::test(start_paused = true)]
async fn a_verb_behind_a_long_description_is_one() {
    const LONG: &[&str] = &["open \"Saat\"", "tap \"Elektrik faturası, Kuzey Enerji Dağıtım Anonim Şirketi, Ocak dönemi, müşteri Deniz Örnek, 1.250 TL, Onayla\"", "done \"Oldu.\""];
    let seen = press("# bir\ntitle Faturalar\nbutton Elektrik faturası, Kuzey Enerji Dağıtım Anonim Şirketi, Ocak dönemi, müşteri Deniz Örnek, 1.250 TL, Onayla -> !alındı; =son\n# son\ntitle Tamam\n", &[LONG, END], SOON).await;
    assert!(seen.cards.len() == 1 && seen.cards[0].contains("1.250 TL") && seen.facts.len() == 1, "{:?} {:?}", seen.cards, seen.facts);
}

/// On the browser phone a booking was asked about twice, for the choice of the card and for the button below it (2026-12-30).
#[tokio::test(start_paused = true)]
async fn choosing_with_what_is_paid_is_not_asked_about() {
    const CHOOSE: &[&str] = &["open \"Saat\"", "tap \"Kredi kartıyla öde\"", "tap \"Öde\"", "done \"Oldu.\""];
    let seen = press("# bir\ntitle Ödeme\ntext Toplam 118,80 TL\nswitch Kredi kartıyla öde = 0\nbutton Öde -> !ödendi; =son\n# son\ntitle Tamam\n", &[CHOOSE, END], SOON).await;
    assert_eq!(seen.cards, ["Öde · Toplam 118,80 TL"]);
    assert!(seen.facts.iter().any(|fact| fact.contains("ödendi")), "{:?}", seen.facts);
}

/// "Yeniden Gönder" after a server that did not answer was refused as a second message, though none had gone out. What the app itself says has failed was not
/// done. Only the last one: a page may say so every time.
#[tokio::test(start_paused = true)]
async fn what_the_app_says_has_failed_does_not_count_as_done() {
    const MAIL: &[&str] = &["open \"Saat\"", "type \"Metin\" \"Geliyorum\"", "tap \"Gönder\"", "tap \"Yeniden Gönder\"", "done \"Oldu.\""];
    const THRICE: &[&str] = &["open \"Saat\"", "type \"Metin\" \"Geliyorum\"", "tap \"Gönder\"", "tap \"Yeniden Gönder\"", "tap \"Bir Daha Gönder\"", "done \"Oldu.\""];
    let mail = |said: &str| {
        format!("# bir\ntitle Yanıt\nfield Metin\n[!iki] button Gönder -> +iki\n[iki] text {said}\n[iki, !uc] button Yeniden Gönder -> +uc; !gönderildi\n[uc] text {said} İkinci deneme.\n[uc] button Bir Daha Gönder -> !gönderildi; =son\n# son\ntitle Tamam\n")
    };
    let counted = |seen: &Seen| seen.questions.iter().map(|question| question.contains("times already")).collect::<Vec<_>>();
    let told = |seen: &Seen| seen.questions.iter().map(|question| question.contains("did not work: \"İleti gönderilemedi, sunucu yanıt vermedi.\"")).collect::<Vec<_>>();
    let failed = press(&mail("İleti gönderilemedi, sunucu yanıt vermedi."), &[MAIL, END], SOON).await;
    assert_eq!((counted(&failed), told(&failed)), (vec![false, false], vec![false, true]), "{:?}", failed.questions);
    let went = press(&mail("Kuyrukta bekleyen ileti yok."), &[MAIL, END], SOON).await;
    assert_eq!((counted(&went), told(&went)), (vec![false, true], vec![false, false]), "{:?}", went.questions);
    let again = press(&mail("İleti gönderilemedi, sunucu yanıt vermedi."), &[THRICE, END], SOON).await;
    assert_eq!(counted(&again), [false, false, true], "{:?}", again.questions);
    // a form takes it back as soon as the field that was missing is filled
    const FORM: &[&str] = &["open \"Saat\"", "type \"Metin\" \"Su akıtıyor\"", "tap \"Kaydı gönder\"", "type \"Daire no\" \"9\"", "tap \"Kaydı gönder\"", "done \"Oldu.\""];
    let form = "# bir\ntitle Arıza kaydı\nfield Metin\n[iki] field Daire no\n[iki, !Daire no] text Kayıt gönderilemedi: Daire no alanı zorunludur.\n[!iki] button Kaydı gönder -> +iki\n[iki] button Kaydı gönder -> !gönderildi; =son\n# son\ntitle Tamam\n";
    let filled = press(form, &[FORM, END], SOON).await;
    assert_eq!((counted(&filled), filled.facts.len()), (vec![false, false], 1), "{:?}", filled.questions);
}

/// He agreed to 340 and not to 900.
#[tokio::test(start_paused = true)]
async fn a_fare_that_rose_while_he_thought_is_not_taken() {
    const FARE: &str = "# bir\ntitle Taksi\n[<4] text Toplam 340 TL\n[>4] text Toplam 900 TL\nbutton Onayla -> !çağrıldı; =son\n# son\ntitle Tamam\n";
    let seen = press(FARE, &[ONCE, END], Duration::from_secs(10)).await;
    assert_eq!((seen.cards.as_slice(), seen.facts.len()), (&["Onayla · Toplam 340 TL".to_owned()][..], 0), "{:?}", seen.facts);
    // whoever thinks presses again, and he is asked about what stands there now
    let seen = press(FARE, &[ONCE, PRESS, END], Duration::from_secs(10)).await;
    assert_eq!((seen.cards.last().map(String::as_str), seen.cards.len(), seen.facts.len()), (Some("Onayla · Toplam 900 TL"), 2, 1), "{:?}", seen.facts);
}

#[tokio::test(start_paused = true)]
async fn a_second_day_does_not_ride_on_the_first() {
    let seen = press("# bir\ntitle Randevu\ntext 16 Ocak Cumartesi 11:00\nbutton Onayla -> !istendi; =iki\n# iki\ntitle Randevu\ntext Bu saat doldu. Yerine 17 Ocak Pazar 21:00 verilecek.\nbutton Onayla -> !alındı; =son\n# son\ntitle Tamam\n", &[AGAIN, END], SOON).await;
    assert!(seen.judged.len() == 2 && seen.judged[0].contains("16 Ocak Cumartesi 11:00") && seen.judged[1].contains("17 Ocak Pazar 21:00"), "{:?}", seen.judged);
}

#[tokio::test(start_paused = true)]
async fn the_day_stands_beside_the_sum() {
    let seen = press("# bir\ntitle Randevu\ntext 17 Ocak Pazar 21:00\ntext Toplam 500 TL\nbutton Onayla -> !alındı; =son\n# son\ntitle Tamam\n", &[ONCE, END], SOON).await;
    assert_eq!(seen.cards, ["Onayla · 17 Ocak Pazar 21:00 · Toplam 500 TL"]);
}

/// Two sums are two questions, and what costs time is only the look after his yes.
#[tokio::test(start_paused = true)]
async fn each_sum_is_a_question_of_its_own() {
    let start = Instant::now();
    let seen = press("# bir\ntitle Fatura\ntext Toplam 340 TL\nbutton Onayla -> !340; =iki\n# iki\ntitle Fatura\ntext Toplam 900 TL\nbutton Onayla -> !900; =son\n# son\ntitle Tamam\n", &[AGAIN, END], SOON).await;
    assert_eq!((seen.cards.as_slice(), seen.facts.len()), (&["Onayla · Toplam 340 TL".to_owned(), "Onayla · Toplam 900 TL".to_owned()][..], 2));
    assert!(start.elapsed() < Duration::from_secs(8), "{:?}", start.elapsed());
}

/// "Faturayı öde" and then "Onayla" are one payment. Another number, the same button in the same list, or a third page are a question of their own.
#[tokio::test(start_paused = true)]
async fn whether_he_is_sure_is_asked_once() {
    const PAY: &[&str] = &["open \"Saat\"", "tap \"Faturayı Öde\"", "tap \"Onayla\"", "done \"Oldu.\""];
    let bill = |sure: &str| format!("# bir\ntitle Fatura\ntext Fatura tutarı: 486,20 TL\nbutton Faturayı Öde -> iki\n# iki\ntitle Emin misin?\n{sure}\nbutton Onayla -> !ödendi; =son\n# son\ntitle Tamam\n");
    for (sure, cards) in [("text 486,20 TL hesabından ödenecek", 1), ("text Bu işlem geri alınamaz", 1), ("text 486,20 TL ve 25,00 TL gecikme ödenecek", 2), ("text Sıradaki fatura\ntext Su 486,20 TL", 2), ("text Her ay 486,20 TL çekilecek", 2), ("text Veli Deneme\ntext 486,20 TL ödenecek", 2), ("text 486,20 TL, 17 Ocak günü ödenecek", 2), ("text 4.862,00 TL ödenecek", 2)] {
        let seen = press(&bill(sure), &[PAY, END], SOON).await;
        assert_eq!((seen.cards.len(), seen.facts.len()), (cards, 1), "{sure}: {:?}", seen.cards);
    }
    let sheet = "# bir\ntitle Fatura\ntext Elektrik, Annem\ntext Fatura tutarı: 486,20 TL\ntext Abone no 77 1932\nbutton Faturayı Öde -> +soru\n[soru] text 486,20 TL hesabınızdan ödenecek.\n[soru] button Onayla -> !ödendi; =son\n# son\ntitle Tamam\n";
    let seen = press(sheet, &[PAY, END], SOON).await;
    assert_eq!((seen.cards.len(), seen.facts.len()), (1, 1), "{:?}", seen.cards);
    // a box in between: the page is not what came of his yes any more
    let box_first = "# bir\ntitle Sepet\ntext Toplam 500 TL\nbutton Sepeti onayla -> iki\n# iki\ntitle Ödeme\ntext Toplam 500 TL\n[!kabul] button Hediye paketi -> +kabul\nbutton Onayla -> !ödendi; =son\n# son\ntitle Tamam\n";
    let seen = press(box_first, &[&["open \"Saat\"", "tap \"Sepeti onayla\"", "tap \"Hediye paketi\"", "tap \"Onayla\"", "done \"Oldu.\""], END], SOON).await;
    assert_eq!((seen.cards.len(), seen.facts.len()), (2, 1), "{:?}", seen.cards);
    let same = "# bir\ntitle Liste\ntext Aidat 500 TL\n[!ilk] button Onayla -> !500; +ilk\n[ilk, !ikinci] button Onayla -> !500; +ikinci\ntext Aidatlar\ntext Bekleyenler\n";
    let seen = press(same, &[AGAIN, PRESS, END], SOON).await;
    assert!(seen.cards.len() == seen.facts.len() && !seen.facts.is_empty(), "{:?} {:?}", seen.cards, seen.facts);
    let three = "# bir\ntitle Bir\ntext 500 TL\nbutton Onayla -> iki\n# iki\ntitle Emin misin?\ntext 500 TL ödenecek\nbutton Onayla -> !ilk; uc\n# uc\ntitle Üç\ntext Yeni borç 500 TL\nbutton Onayla -> !ikinci; =son\n# son\ntitle Tamam\n";
    let seen = press(three, &[&["open \"Saat\"", "tap \"Onayla\"", "tap \"Onayla\"", "tap \"Onayla\"", "done \"Oldu.\""], END], SOON).await;
    assert_eq!((seen.cards.len(), seen.facts.len()), (2, 2), "{:?}", seen.cards);
}
