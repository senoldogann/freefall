//! The owner does what only he can do, with pauses, and nobody takes the page from him before he is done.
//! `cargo test --features live-eval --test handover -- --ignored --nocapture` asks the real Claude about the same pages.

use std::collections::VecDeque;

use freefall::agent::Outcome;
use freefall::ax::archive::ObjectRef;
use freefall::ax::{Element, Rect, traits};
use freefall::core::inquiry::Inquiry;
use freefall::core::job::{Gate, Job, Need};
use freefall::core::order::Order;
use freefall::core::screen::{Screen, encode};
use freefall::jobs::{self, Broken, Crew, Runner};
use freefall::store::{Keep, StoreError};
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
        object: ObjectRef { pid: 1, id: y as u64, is_app: false },
        parent: None,
        depth: 0,
        label: label.into(),
        value: String::new(),
        placeholder: String::new(),
        identifier: String::new(),
        frame: Rect { x: 0.0, y, width: 440.0, height },
        kind: 9,
        traits: traits::BUTTON,
        is_focused: false,
        children: Vec::new(),
    };
    let rows = labels.iter().enumerate().map(|(i, label)| element(label, 100.0 + 60.0 * i as f64, 50.0));
    let page = encode(app, &std::iter::once(element(app, 0.0, 956.0)).chain(rows).collect::<Vec<_>>());
    Screen { bundle_id: "test.app".into(), ..page }
}

fn gate(errand: &Errand, now: DateTime) -> Gate {
    Gate::by_hand(errand.need, errand.what, errand.app, "test.app", &screen(errand.app, errand.page), now)
}

#[derive(Default)]
struct Shelf(Vec<Job>);

impl Keep for Shelf {
    fn all(&self) -> &[Job] {
        &self.0
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        self.0 = jobs;
        Ok(())
    }
}

/// An owner who does one step after the other, and somebody who tells rightly how far he is.
struct Owner {
    errand: &'static Errand,
    shelf: Shelf,
    now: DateTime,
    pages: VecDeque<Screen>,
    asked: usize,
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
        panic!("nobody has said that he is done")
    }

    async fn check(&mut self, _job: &Job, _number: usize) -> Result<bool, Broken> {
        Ok(false)
    }

    async fn repeat(&mut self, _key: &str, _order: &Order) -> Option<Result<String, String>> {
        None
    }

    async fn lead_to(&mut self, _gate: &Gate) -> Result<(), Broken> {
        Ok(())
    }

    async fn look(&mut self) -> Option<Screen> {
        self.pages.front().cloned()
    }

    async fn is_finished(&mut self, _job: &Job, _gate: &Gate, page: &Screen) -> bool {
        self.asked += 1;
        self.errand.then.iter().any(|(is_done, labels)| *is_done && screen(self.errand.app, labels) == *page)
    }

    fn show(&mut self, _job: &Job, _card: Option<&Inquiry>) {}

    fn conclude(&mut self, _job: &Job, _text: &str, _has_worked: bool) {}
}

async fn called(errand: &'static Errand) -> (Runner, Owner) {
    let now = date(2026, 12, 26).at(18, 42, 0, 0);
    let mut owner = Owner { errand, shelf: Shelf::default(), now, pages: VecDeque::from([screen(errand.app, errand.page)]), asked: 0 };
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
            owner.pages = VecDeque::from([screen(errand.app, labels)]);
            wait(&mut runner, &mut owner, 20).await;
            assert_eq!(runner.open_call(&owner.shelf).is_none(), *is_done, "{}: {labels:?}", errand.what);
            // however long he takes, nobody is asked about a page twice, or about one that is still loading
            assert!(owner.asked <= before + 1, "{}: {labels:?}", errand.what);
            if *is_done {
                break;
            }
        }
        // whoever goes on knows what he did
        let brief = owner.shelf.0[0].brief(1);
        assert!(brief.contains(errand.what) && brief.contains("with his own hand"), "{brief}");
    }
}

#[tokio::test]
async fn a_count_that_runs_is_no_new_page_and_his_word_counts_at_once() {
    let (mut runner, mut owner) = called(&ERRANDS[1]).await;
    for left in (10..50).rev() {
        owner.pages = VecDeque::from([screen("Trendyol", &["Doğrulama Kodu", "Telefonuna gönderdiğimiz 6 haneli kodu gir", "Güvenlik için", "Yardım", "Kodu almadım", "Farklı numara", "Gizlilik", "Koşullar", "Geri", "Onayla", &format!("Kodu yeniden gönder 00:{left}")])]);
        wait(&mut runner, &mut owner, 1).await;
    }
    assert_eq!((owner.asked, runner.open_call(&owner.shelf).is_some()), (1, true));
    let now = owner.now;
    assert_eq!(runner.hear(&mut owner.shelf, "Hazır", now).expect("kept"), Some("Tamam."));
    assert!(runner.open_call(&owner.shelf).is_none());
}

#[cfg(feature = "live-eval")]
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn claude_tells_whether_he_is_done() {
    use freefall::brain::{Brain, Thinker};
    use freefall::handover::{WATCHER, is_done};
    let now = date(2026, 12, 26).at(18, 42, 0, 0);
    let (mut early, mut late, mut all) = (Vec::new(), Vec::new(), 0);
    for errand in &ERRANDS {
        for (expected, labels) in errand.then {
            let mut mind = Brain::start(&Thinker::plan("claude-sonnet-5-6"), WATCHER);
            let start = std::time::Instant::now();
            let told = is_done(&mut mind, errand.said, &gate(errand, now), &screen(errand.app, labels)).await.expect("Claude answers");
            println!("{:>5} ms  {}  {}: {labels:?}", start.elapsed().as_millis(), if told == *expected { "right" } else { "WRONG" }, if told { "done" } else { "busy" });
            all += 1;
            match (told, *expected) {
                (true, false) => early.push(labels),
                (false, true) => late.push(labels),
                _ => {}
            }
        }
    }
    println!("{all} pages, too early {early:?}, not noticed {late:?}");
    // he can say that he is done, but nobody gives him back a page that was taken from him
    assert!(early.is_empty() && late.len() <= 1);
}
