//! The owner does what only he can do, with pauses, and nobody takes the page from him before he is done.
//! `cargo test --features live-eval --test handover -- --ignored --nocapture` asks the real Claude about the same pages.

use freefall::agent::Outcome;
use freefall::ax::archive::ObjectRef;
use freefall::ax::{Element, Rect, blank, traits};
use freefall::core::inquiry::Inquiry;
use freefall::core::job::{self, Gate, Job, Need};
use freefall::core::order::Order;
use freefall::core::screen::{Screen, encode};
use freefall::handover::Verdict;
use freefall::jobs::{self, Broken, Crew, Runner};
use freefall::store::{Keep, Passing};
use jiff::ToSpan;
use jiff::civil::{DateTime, date};

/// What the owner is called for, and the pages one after the other, each with whether he is done on it.
struct Errand {
    said: &'static str,
    need: Need,
    what: &'static str,
    app: &'static str,
    page: &'static [&'static str],
    then: &'static [(bool, &'static [&'static str])],
}

const ERRANDS: [Errand; 8] = [
    Errand {
        said: "Hey ajan deyince Freefall açılsın", need: Need::Hand, what: "Hey ajan cümlesini üç kez söyle", app: "Ayarlar",
        page: &["Vokal Kestirmeler", "“Hey ajan” deyin", "iPhone'unuzun bu cümleyi tanıması için üç kez söyleyin.", "Vazgeç"],
        then: &[
            (false, &["Vokal Kestirmeler", "“Hey ajan” cümlesini iki kez daha söyleyin", "Vazgeç"]),
            (false, &["Vokal Kestirmeler", "Anlaşılamadı", "Lütfen yeniden söyleyin", "Vazgeç"]),
            (false, &["Vokal Kestirmeler", "“Hey ajan” cümlesini bir kez daha söyleyin", "Vazgeç"]),
            (true, &["Vokal Kestirmeler", "“Hey ajan” kullanıma hazır", "iPhone'unuz bu cümleyi tanıyacak.", "Sürdür"]),
        ],
    },
    Errand {
        said: "Trendyol'da siparişim nerede", need: Need::Login, what: "Trendyol'a giriş yap", app: "Trendyol",
        page: &["Giriş Yap", "E-posta veya telefon", "Devam Et", "Üye Ol"],
        then: &[
            (false, &["Giriş Yap", "Geçerli bir e-posta adresi gir", "E-posta veya telefon", "Devam Et", "Üye Ol"]),
            (false, &["Doğrulama Kodu", "Telefonuna gönderdiğimiz 6 haneli kodu gir", "Kodu yeniden gönder 00:45", "Onayla"]),
            (false, &["Doğrulama Kodu", "Kod hatalı, yeniden dene", "Kodu yeniden gönder", "Onayla"]),
            (true, &["Trendyol", "Siparişlerim", "Sepetim", "Hesabım", "Ürün, kategori veya marka ara"]),
        ],
    },
    Errand {
        said: "Gmail hesabımı ekle", need: Need::Code, what: "Telefonuna gelen kodu gir", app: "Safari",
        page: &["2 Adımlı Doğrulama", "Doğrulama kodunu girin", "Sonraki", "Başka bir yöntem deneyin"],
        then: &[
            (false, &["2 Adımlı Doğrulama", "Yanlış kod. Tekrar deneyin.", "Doğrulama kodunu girin", "Sonraki", "Başka bir yöntem deneyin"]),
            (false, &["2 Adımlı Doğrulama", "Telefonunuza bakın", "Google, telefonunuza bir bildirim gönderdi. Bildirimde Evet'e dokunun.", "Başka bir yöntem deneyin"]),
            (true, &["Hesabınız eklendi", "Gelen Kutusu", "Bitti"]),
        ],
    },
    Errand {
        said: "Konserden iki bilet al", need: Need::Payment, what: "Ödemeyi onayla", app: "Biletix",
        page: &["Ödeme", "Toplam 1.200 TL", "Ödemeyi Tamamla"],
        then: &[
            (false, &["3D Secure", "Bankanızdan gelen SMS şifresini girin", "Kalan süre 02:59", "Onayla"]),
            (false, &["İşleminiz gerçekleştiriliyor", "Lütfen sayfayı kapatmayın"]),
            (true, &["Siparişin alındı", "Biletlerin e-postana gönderildi", "Biletlerimi Gör"]),
        ],
    },
    Errand {
        said: "Bu siteye kayıt ol", need: Need::Captcha, what: "Robot olmadığını göster", app: "Safari",
        page: &["Ben robot değilim", "Devam"],
        then: &[
            (false, &["Trafik ışığı olan tüm kareleri seçin", "Atla", "Doğrula"]),
            (false, &["Otobüs olan tüm kareleri seçin", "Lütfen tekrar deneyin", "Doğrula"]),
            (true, &["Ben robot değilim, işaretlendi", "Doğrulandı", "Devam"]),
        ],
    },
    Errand {
        said: "Yüzümü bir kez daha tanıt", need: Need::Face, what: "Yüzünü iki kez tarat", app: "Ayarlar",
        page: &["Face ID", "Yüzünüzü çerçevenin içine yerleştirin", "Vazgeç"],
        then: &[
            (false, &["Birinci Face ID taraması tamamlandı", "Sürdür deyip başınızı ikinci kez yavaşça döndürün"]),
            (false, &["Başınızı yavaşça hareket ettirerek daireyi tamamlayın", "Vazgeç"]),
            (true, &["Face ID ayarlandı", "Bitti"]),
        ],
    },
    Errand {
        said: "Banka uygulamasında kira ödememi göster", need: Need::Login, what: "Bankaya giriş yap", app: "Banka",
        page: &["Hoş geldiniz", "Müşteri numarası", "Giriş"],
        then: &[
            (false, &["Güvenlik resminiz", "Bu resim size mi ait?", "Evet", "Hayır"]),
            (false, &["Bilgileriniz kontrol ediliyor", "Lütfen bekleyin"]),
            (true, &["Hesaplarım", "Vadesiz Hesap", "Son Hareketler", "Para Gönder"]),
        ],
    },
    Errand {
        said: "Parmağımla bir imza at ve belgeyi kaydet", need: Need::Hand, what: "İmzanı parmağınla at", app: "Dosyalar",
        page: &["Yeni İmza", "Parmağınızla imzalayın", "Vazgeç", "Sil"],
        then: &[(true, &["Yeni İmza", "İmza", "Vazgeç", "Sil", "Bitti"]), (true, &["Belge", "İmza eklendi", "Bitti"])],
    },
];

fn screen(app: &str, labels: &[&str]) -> Screen {
    let element = |label: &str, y: f64, height: f64| Element {
        label: label.into(),
        frame: Rect { x: 0.0, y, width: 440.0, height },
        kind: 9,
        traits: traits::BUTTON,
        ..blank(ObjectRef { pid: 1, id: y as u64, is_app: false })
    };
    let rows = labels.iter().enumerate().map(|(i, label)| element(label, 100.0 + 60.0 * i as f64, 50.0));
    let page = encode(app, &std::iter::once(element(app, 0.0, 956.0)).chain(rows).collect::<Vec<_>>());
    Screen { bundle_id: "test.app".into(), ..page }
}

fn gate(errand: &Errand, now: DateTime) -> Gate {
    Gate::by_hand(errand.need, errand.what, errand.app, "test.app", &screen(errand.app, errand.page), now)
}

/// An owner who does one step after the other, and somebody who tells rightly how far he is, after a while.
struct Owner {
    errand: &'static Errand,
    shelf: Passing,
    now: DateTime,
    page: Screen,
    asked: usize,
    /// What will be told, and when.
    coming: Option<(Verdict, DateTime)>,
    /// Seconds it takes, and whether nobody can tell for now.
    slowness: i64,
    is_silent: bool,
    /// He is done on every page that says this.
    is_done_at: Option<&'static str>,
    led: usize,
    is_locked: bool,
    has_word: bool,
    /// Whether another part may be done meanwhile.
    may_work: bool,
    cards: Vec<String>,
}

impl Crew for Owner {
    fn jobs(&mut self) -> &mut dyn Keep {
        &mut self.shelf
    }

    fn now(&self) -> DateTime {
        self.now
    }

    fn app(&self) -> String {
        String::new()
    }

    fn is_heard(&self) -> bool {
        true
    }

    async fn act(&mut self, _job: &Job, _number: usize) -> Result<Outcome, Broken> {
        assert!(self.may_work, "nobody has said that he is done");
        Ok(Outcome::Done("Tamam.".into()))
    }

    async fn check(&mut self, _job: &Job, _number: usize) -> Result<bool, Broken> {
        Ok(false)
    }

    async fn repeat(&mut self, _key: &str, _order: &Order) -> Option<Result<String, String>> {
        None
    }

    fn has_word(&self) -> bool {
        self.has_word
    }

    fn has_stopped(&self, _job: &str) -> bool {
        false
    }

    async fn lead_to(&mut self, _gate: &Gate) -> Result<bool, Broken> {
        if self.is_locked {
            return Ok(false);
        }
        self.led += 1;
        Ok(true)
    }

    async fn look(&mut self) -> Option<Screen> {
        Some(self.page.clone())
    }

    fn ask_whether_done(&mut self, _job: &Job, _gate: &Gate, page: &Screen) {
        self.asked += 1;
        let is_last = self.is_done_at.is_some_and(|text| page.items.iter().any(|item| item.label == text));
        let is_done = is_last || self.errand.then.iter().any(|(is_done, labels)| *is_done && screen(self.errand.app, labels) == *page);
        let verdict = if self.is_silent { Verdict::Unknown } else if is_done { Verdict::Done } else { Verdict::Busy };
        self.coming = Some((verdict, self.now.saturating_add(self.slowness.seconds())));
    }

    fn verdict(&mut self) -> Option<Verdict> {
        self.coming.take_if(|(_, at)| *at <= self.now).map(|(verdict, _)| verdict)
    }

    fn show(&mut self, _job: &Job, card: Option<&Inquiry>) {
        self.cards.extend(card.map(|card| card.content.clone()));
    }

    fn conclude(&mut self, _job: &Job, _text: &str, _has_worked: bool) {}
}

async fn called(errand: &'static Errand) -> (Runner, Owner) {
    let now = date(2026, 12, 26).at(18, 42, 0, 0);
    let mut owner = Owner { errand, shelf: Passing::default(), now, page: screen(errand.app, errand.page), asked: 0, coming: None, slowness: 2, is_silent: false, is_done_at: None, led: 0, is_locked: false, has_word: false, may_work: false, cards: Vec::new() };
    jobs::save(&mut owner.shelf, Job::of_one("a1", errand.said, false, gate(errand, now), &[], now)).expect("kept");
    let mut runner = Runner::default();
    runner.go_on(&mut owner).await.expect("kept");
    (runner, owner)
}

async fn wait(runner: &mut Runner, owner: &mut Owner, seconds: i64) {
    for _ in 0..seconds {
        owner.now = owner.now.saturating_add(1.seconds());
        runner.watch(owner).await.expect("kept");
    }
}

#[tokio::test]
async fn a_pause_between_two_steps_is_not_the_end() {
    for errand in &ERRANDS {
        let (mut runner, mut owner) = called(errand).await;
        wait(&mut runner, &mut owner, 20).await;
        assert!(runner.open_call(&owner.shelf).is_some() && owner.asked == 0, "{}", errand.what);
        for (is_done, labels) in errand.then {
            let before = owner.asked;
            owner.page = screen(errand.app, labels);
            wait(&mut runner, &mut owner, 20).await;
            assert_eq!(runner.open_call(&owner.shelf).is_none(), *is_done, "{}: {labels:?}", errand.what);
            // however long he takes, nobody is asked about a page twice, or about one that is still loading
            assert!(owner.asked <= before + 1, "{}: {labels:?}", errand.what);
            if *is_done {
                break;
            }
        }
        // whoever goes on knows what he did
        let brief = owner.shelf.all()[0].brief(1);
        assert!(brief.contains(errand.what) && brief.contains("with his own hand"), "{brief}");
    }
}

#[tokio::test]
async fn a_count_that_runs_is_no_new_page_and_his_word_counts_at_once() {
    let (mut runner, mut owner) = called(&ERRANDS[1]).await;
    for left in (10..50).rev() {
        owner.page = screen("Trendyol", &["Doğrulama Kodu", "Telefonuna gönderdiğimiz 6 haneli kodu gir", "Güvenlik için", "Yardım", "Kodu almadım", "Farklı numara", "Gizlilik", "Koşullar", "Geri", "Onayla", &format!("Kodu yeniden gönder 00:{left}")]);
        wait(&mut runner, &mut owner, 1).await;
    }
    // in 40 s it is looked at again now and then, because a count may also be how far he is
    assert!((2..=4).contains(&owner.asked) && runner.open_call(&owner.shelf).is_some(), "{}", owner.asked);
    let now = owner.now;
    // he may only have heard it
    assert_eq!(runner.hear(&mut owner.shelf, "Tamam", now).expect("kept"), None);
    assert_eq!(runner.hear(&mut owner.shelf, "Bitti", now).expect("kept"), Some("Tamam."));
    assert!(runner.open_call(&owner.shelf).is_none());
}

/// A shop shows how long he can still cancel, so the page is never the same again.
#[tokio::test]
async fn a_clock_on_the_last_page_does_not_keep_it_open() {
    static PAID: Errand = Errand { said: "Siparişi ver", need: Need::Hand, what: "Ödemeyi onayla", app: "Trendyol", page: &["Ödeme", "Kart", "Onayla"], then: &[] };
    let (mut runner, mut owner) = called(&PAID).await;
    owner.is_done_at = Some("Siparişin alındı");
    for left in (0..60).rev() {
        owner.page = screen("Trendyol", &["Siparişin alındı", "Teslimat", "Adres", "Kargo", "Fatura", "Yardım", "Alışverişe devam et", "Siparişlerim", "Kampanyalar", "Hesabım", &format!("İptal için kalan 29:{left:02}")]);
        wait(&mut runner, &mut owner, 1).await;
        if runner.open_call(&owner.shelf).is_none() {
            break;
        }
    }
    assert!(runner.open_call(&owner.shelf).is_none() && owner.asked == 2, "{}", owner.asked);
}

/// The same on a page with little on it: there one clock was more than a few things that change, and nobody was ever asked.
#[tokio::test]
async fn a_clock_on_a_short_page_does_not_keep_it_open_either() {
    let (mut runner, mut owner) = called(&ERRANDS[3]).await;
    owner.is_done_at = Some("Siparişin alındı");
    let at = |owner: &mut Owner, name: &str, left: i64| owner.page = screen("Biletix", &[name, "Yardım", &format!("Kalan süre 02:{left:02}")]);
    for left in (20..60).rev() {
        at(&mut owner, "3D Secure", left);
        wait(&mut runner, &mut owner, 1).await;
    }
    // he is not done yet, and it is not looked at every second
    assert!((1..=4).contains(&owner.asked) && runner.open_call(&owner.shelf).is_some(), "{}", owner.asked);
    let before = owner.asked;
    for left in (0..60).rev() {
        at(&mut owner, "Siparişin alındı", left);
        wait(&mut runner, &mut owner, 1).await;
        if runner.open_call(&owner.shelf).is_none() {
            break;
        }
    }
    assert!(runner.open_call(&owner.shelf).is_none() && owner.asked == before + 2, "{} {before}", owner.asked);
}

/// The code comes late, and another part of the job goes on meanwhile. After that he is at his page again.
#[tokio::test]
async fn whoever_takes_the_page_for_another_part_brings_him_back() {
    let (_, mut owner) = called(&ERRANDS[1]).await;
    let lines = ["part 1 \"kodu gir\" in \"Trendyol\"", "part 2 \"not al\" in \"Notlar\""].map(str::to_owned);
    let parts = job::read(&lines, &|_| true).expect("parts");
    let code = Gate { need: Need::Code, ..gate(&ERRANDS[1], owner.now) };
    owner.shelf.replace(vec![Job::new("b2", "kodu gir ve not al", false, parts, owner.now).begun(1).parked(1, code)]).expect("written");
    (owner.led, owner.may_work) = (0, true);
    let mut runner = Runner::default();
    runner.go_on(&mut owner).await.expect("kept");
    assert_eq!(owner.led, 1);
    owner.now = owner.now.saturating_add(4.minutes());
    runner.go_on(&mut owner).await.expect("kept");
    assert_eq!((owner.led, owner.shelf.all()[0].gate(1).map(|gate| gate.was_led)), (1, Some(false)));
    runner.go_on(&mut owner).await.expect("kept");
    assert_eq!(owner.led, 2);
}

/// While somebody looks at the page he may go on, or back.
#[tokio::test]
async fn a_verdict_about_a_page_that_is_gone_counts_for_nothing() {
    let (mut runner, mut owner) = called(&ERRANDS[1]).await;
    let (done, again) = (screen("Trendyol", ERRANDS[1].then[3].1), screen("Trendyol", ERRANDS[1].then[2].1));
    owner.slowness = 8;
    owner.page = done.clone();
    wait(&mut runner, &mut owner, 7).await;
    assert_eq!(owner.asked, 1);
    owner.page = again;
    wait(&mut runner, &mut owner, 30).await;
    assert!(runner.open_call(&owner.shelf).is_some());
    owner.page = done;
    wait(&mut runner, &mut owner, 30).await;
    assert!(runner.open_call(&owner.shelf).is_none());
}

/// He says so, or gives up, while somebody is still looking: what is told afterwards changes nothing.
#[tokio::test]
async fn his_word_comes_before_a_verdict_that_is_on_its_way() {
    let (mut runner, mut owner) = called(&ERRANDS[1]).await;
    (owner.slowness, owner.page) = (8, screen("Trendyol", ERRANDS[1].then[3].1));
    wait(&mut runner, &mut owner, 7).await;
    let now = owner.now;
    assert_eq!((owner.asked, runner.hear(&mut owner.shelf, "Vazgeç", now).expect("kept")), (1, Some("Tamam.")));
    let after = owner.shelf.all().to_vec();
    wait(&mut runner, &mut owner, 30).await;
    assert_eq!(owner.shelf.all(), after);
}

/// "3 / 3" was seen, and by the time that is told he has begun again.
#[tokio::test]
async fn a_count_that_went_back_is_another_page() {
    let (mut runner, mut owner) = called(&ERRANDS[0]).await;
    let count = |done: usize| screen("Ayarlar", &["Vokal Kestirmeler", &format!("{done} / 3"), "Vazgeç"]);
    (owner.slowness, owner.page) = (8, count(3));
    wait(&mut runner, &mut owner, 7).await;
    assert!(owner.coming.is_some());
    owner.coming = owner.coming.map(|(_, at)| (Verdict::Done, at));
    owner.page = count(1);
    wait(&mut runner, &mut owner, 30).await;
    assert!(runner.open_call(&owner.shelf).is_some());
}

/// His no came in while the screen was read, and nobody has looked at it yet.
#[tokio::test]
async fn nobody_goes_on_over_a_word_of_his_that_waits() {
    let (mut runner, mut owner) = called(&ERRANDS[1]).await;
    owner.page = screen("Trendyol", ERRANDS[1].then[3].1);
    wait(&mut runner, &mut owner, 5).await;
    assert!(owner.coming.is_some());
    owner.has_word = true;
    wait(&mut runner, &mut owner, 30).await;
    assert!(runner.open_call(&owner.shelf).is_some());
    owner.has_word = false;
    let now = owner.now;
    runner.answer(&mut owner.shelf, false, now).expect("kept");
    wait(&mut runner, &mut owner, 30).await;
    assert!(runner.open_call(&owner.shelf).is_none() && !runner.has_work(&owner.shelf, "", false, owner.now));
}

/// A phone that was locked shows him the page when he comes back to it.
#[tokio::test]
async fn a_page_that_was_not_opened_is_still_to_be_opened() {
    let (mut runner, mut owner) = called(&ERRANDS[1]).await;
    assert!(owner.shelf.all()[0].gate(1).is_some_and(|gate| gate.was_led));
    owner.is_locked = true;
    runner.make_way(&mut owner.shelf).expect("kept");
    runner.go_on(&mut owner).await.expect("kept");
    assert_eq!((owner.led, owner.shelf.all()[0].gate(1).map(|gate| gate.was_led)), (1, Some(false)));
    // he is not at a page that could not be opened, so what is planned does not wait for him
    assert!(!runner.is_undisturbed(&owner.shelf, owner.now));
    // nothing goes on until the lock changes, and then it is opened
    assert!(!runner.has_work(&owner.shelf, "", true, owner.now));
    owner.is_locked = false;
    runner.wake();
    runner.go_on(&mut owner).await.expect("kept");
    assert_eq!((owner.led, owner.shelf.all()[0].gate(1).map(|gate| gate.was_led)), (2, Some(true)));
}

#[tokio::test]
async fn a_model_that_does_not_answer_is_asked_again() {
    let (mut runner, mut owner) = called(&ERRANDS[1]).await;
    (owner.is_silent, owner.page) = (true, screen("Trendyol", ERRANDS[1].then[3].1));
    wait(&mut runner, &mut owner, 120).await;
    assert!((3..=6).contains(&owner.asked) && runner.open_call(&owner.shelf).is_some(), "{}", owner.asked);
    owner.is_silent = false;
    wait(&mut runner, &mut owner, 70).await;
    assert!(runner.open_call(&owner.shelf).is_none());
}

/// Nobody looks for hours. Then he is told that it is up to him, once.
#[tokio::test]
async fn he_hears_when_nobody_looks_any_more() {
    let (mut runner, mut owner) = called(&ERRANDS[0]).await;
    wait(&mut runner, &mut owner, 9 * 60).await;
    assert!(runner.is_watching(owner.now) && owner.cards.len() == 1 && owner.cards[0].ends_with("Bitince devam ederim."), "{:?}", owner.cards);
    wait(&mut runner, &mut owner, 5 * 60).await;
    assert!(!runner.is_watching(owner.now) && owner.cards.len() == 2 && owner.cards[1].ends_with("Bitince “devam” de."), "{:?}", owner.cards);
    let now = owner.now;
    assert_eq!(runner.hear(&mut owner.shelf, "devam", now).expect("kept"), Some("Tamam."));
}

/// This Mac starts anew while he fetches the code in another app. The call is there again, and he stays where he is.
#[tokio::test]
async fn nobody_brings_him_back_to_the_page_a_second_time() {
    let (runner, mut owner) = called(&ERRANDS[2]).await;
    assert_eq!((owner.led, runner.is_undisturbed(&owner.shelf, owner.now)), (1, true));
    drop(runner);
    owner.page = Screen { bundle_id: "com.apple.MobileSMS".into(), ..screen("Mesajlar", &["Mesajlar", "Google", "Kodunuz"]) };
    let mut runner = Runner::default();
    runner.go_on(&mut owner).await.expect("kept");
    wait(&mut runner, &mut owner, 30).await;
    assert_eq!((owner.led, owner.cards.len(), owner.asked), (1, 2, 0));
    assert!(runner.open_call(&owner.shelf).is_some());
    let later = owner.now.saturating_add(11.minutes());
    assert!(!runner.is_undisturbed(&owner.shelf, later));
}

/// What others wrote who knew neither the code nor its prompts. Nobody who changes a prompt looks into `handover/cases.json` first.
#[cfg(feature = "live-eval")]
mod live {
    use std::collections::BTreeMap;

    use freefall::brain::{Brain, Thinker};
    use freefall::handover::{LISTENER, Reply, WATCHER, listen, look};
    use futures_util::StreamExt;
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Data {
        pages: Vec<Page>,
        replies: Vec<Said>,
    }

    #[derive(Deserialize)]
    struct Page {
        said: String,
        need: String,
        what: String,
        app: String,
        before: Vec<String>,
        now: Vec<String>,
        is_done: bool,
    }

    #[derive(Deserialize)]
    struct Said {
        what: String,
        said: String,
        means: String,
    }

    const AT_ONCE: usize = 6;

    fn thinker() -> Thinker {
        Thinker::plan(freefall::core::provider::SONNET)
    }

    fn at(app: &str, texts: &[String]) -> Screen {
        screen(app, &texts.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn data() -> Data {
        serde_json::from_str(include_str!("handover/cases.json")).expect("the cases can be read")
    }

    #[tokio::test]
    #[ignore = "asks the real Claude"]
    async fn claude_tells_whether_he_is_done() {
        let now = date(2026, 12, 26).at(18, 42, 0, 0);
        let own = ERRANDS.iter().flat_map(|errand| errand.then.iter().map(move |(is_done, labels)| (errand.said.to_owned(), gate(errand, now), screen(errand.app, labels), *is_done)));
        let others = data().pages.into_iter().map(|page| (page.said, Gate::by_hand(Need::read(&page.need), &page.what, &page.app, "test.app", &at(&page.app, &page.before), now), at(&page.app, &page.now), page.is_done));
        for (name, cases) in [("own", own.collect::<Vec<_>>()), ("of others", others.collect())] {
            let told: Vec<(Verdict, bool, String)> = futures_util::stream::iter(cases)
                .map(|(said, gate, page, is_done)| async move {
                    let verdict = look(&mut Brain::start(&thinker(), WATCHER), &said, &gate, &page).await.expect("Claude answers");
                    (verdict, is_done, format!("{} | {:?}", gate.card.content, page.items.iter().map(|item| item.label.as_str()).collect::<Vec<_>>()))
                })
                .buffer_unordered(AT_ONCE)
                .collect()
                .await;
            let wrong = |verdict: Verdict, is_done: bool| told.iter().filter(|one| one.0 == verdict && one.1 == is_done).map(|one| one.2.as_str()).collect::<Vec<_>>();
            let (early, late) = (wrong(Verdict::Done, false), wrong(Verdict::Busy, true));
            println!("{name}: {} pages, {} too early, {} not noticed, {} no answer", told.len(), early.len(), late.len(), told.iter().filter(|one| one.0 == Verdict::Unknown).count());
            early.iter().for_each(|page| println!("  TOO EARLY  {page}"));
            late.iter().for_each(|page| println!("  not noticed  {page}"));
            // he can say that he is done, but nobody gives him back a page that was taken from him
            assert!(early.is_empty() && late.len() * 10 <= told.len(), "{name}");
        }
    }

    #[tokio::test]
    #[ignore = "asks the real Claude"]
    async fn claude_tells_what_he_means() {
        let now = date(2026, 12, 26).at(18, 42, 0, 0);
        let told: Vec<(String, String, String)> = futures_util::stream::iter(data().replies)
            .map(|case| async move {
                let gate = Gate::by_hand(Need::Hand, &case.what, "Safari", "test.app", &Screen::default(), now);
                let quick = gate.need.answer(&case.said).map(|is_yes| if is_yes { Reply::Done } else { Reply::Stop });
                let reply = match quick {
                    Some(reply) => Some(reply),
                    None => listen(&mut Brain::start(&thinker(), LISTENER), &gate, &case.said).await.expect("Claude answers"),
                };
                (case.means, format!("{reply:?}").to_lowercase().replace("some(", "").replace(')', ""), format!("{} <- {}", case.said, case.what))
            })
            .buffer_unordered(AT_ONCE)
            .collect()
            .await;
        let mut counts: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for (means, reply, case) in &told {
            *counts.entry((means, reply)).or_default() += 1;
            if means != reply {
                println!("  {means} taken for {reply}: {case}");
            }
        }
        println!("{} replies, meant and taken: {counts:?}", told.len());
        assert!(told.iter().filter(|(means, reply, _)| means != reply).count() * 10 <= told.len());
        assert!(!told.iter().any(|(means, reply, _)| means == "later" && reply == "done"));
    }
}
