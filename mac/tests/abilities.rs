//! What the phone does at once: which sentences ask for it without anybody thinking, what only sounds like it, and what comes
//! of it on the simulated phone.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use freefall::abilities;
use freefall::agent::Outcome;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::OWN;
use freefall::core::layout::Layout;
use phone::request::{Team, carry_out};
use phone::{HOME, World};
use tokio::sync::mpsc;

const NOTES: &str = "com.apple.mobilenotes";
const MAPS: &str = "com.apple.Maps";
const CHATS: &str = "net.whatsapp.WhatsApp";

fn installed() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app(CHATS, "WhatsApp"), app("com.spotify.client", "Spotify"), app(NOTES, "Notes"), app("com.apple.mobiletimer", "Clock"), app("com.apple.mobilephone", "Phone"), app("com.apple.Music", "Music"), app(MAPS, "Maps")])
}

const ASKED: [(&str, &[&str]); 65] = [
    ("Telefondaki uygulamaları kapat", &["close all"]),
    ("telefondaki tüm uygulamaları kapat", &["close all"]),
    ("Açık olan bütün uygulamaları kapatır mısın", &["close all"]),
    ("Arka planda çalışan uygulamaları kapat lütfen", &["close all"]),
    ("Şu an açık uygulamaların hepsini kapat", &["close all"]),
    ("Bütün uygulamaları kapatabilir misin", &["close all"]),
    ("WhatsApp dışındaki tüm uygulamaları kapat", &["close all but \"WhatsApp\""]),
    ("Spotify hariç bütün uygulamaları kapat", &["close all but \"Spotify\""]),
    ("WhatsApp'ı kapat", &["close \"WhatsApp\""]),
    ("whatsappı kapatır mısın", &["close \"whatsapp\""]),
    ("Spotify uygulamasını kapat", &["close \"Spotify\""]),
    ("Notları kapat", &["close \"Notlar\""]),
    ("Telefonu kilitle", &["lock"]),
    ("Ekranı kapatır mısın", &["lock"]),
    ("Ekran görüntüsü al", &["screenshot"]),
    ("Bir ekran görüntüsü çeker misin", &["screenshot"]),
    ("Bu ekranın görüntüsünü al", &["screenshot"]),
    ("Sesi aç", &["sound up"]),
    ("Sesi biraz daha aç", &["sound up"]),
    ("Telefonun sesini açar mısın", &["sound up"]),
    ("Sesi kıs", &["sound down"]),
    ("Sesi biraz kısar mısın", &["sound down"]),
    ("Sesi kapat", &["sound 0"]),
    ("Sesi sonuna kadar aç", &["sound 100"]),
    ("Sesi yüzde 40 yap", &["sound 40"]),
    ("Sesi %40 yap", &["sound %40"]),
    ("Sesi yüzde 70'e getir", &["sound 70"]),
    ("Sesi yarıya indir", &["sound 50"]),
    ("Parlaklığı artır", &["light up"]),
    ("Ekranın parlaklığını biraz artır", &["light up"]),
    ("Ekran parlaklığını düşür", &["light down"]),
    ("Parlaklığı yüzde 20 yap", &["light 20"]),
    ("Parlaklığı en aza indir", &["light 0"]),
    ("Müziği durdur", &["media pause"]),
    ("Müziği kapat", &["media pause"]),
    ("Çalan şarkıyı durdur", &["media pause"]),
    ("Müziği devam ettir", &["media play"]),
    ("Müziğe devam et", &["media play"]),
    ("Sonraki şarkı", &["media next"]),
    ("Bir sonraki şarkıya geç", &["media next"]),
    ("Şarkıyı geçer misin", &["media next"]),
    ("Önceki şarkıya dön", &["media previous"]),
    ("Karanlık modu aç", &["dark on"]),
    ("Karanlık moda geçer misin", &["dark on"]),
    ("Telefonu karanlık moda al", &["dark on"]),
    ("Karanlık modu kapat", &["dark off"]),
    ("Aydınlık moda geç", &["dark off"]),
    ("Denetim Merkezi'ni aç", &["show controls", "done \"Denetim Merkezi açık.\""]),
    ("Bildirimleri göster", &["show notifications", "done \"Bildirimlerin açık.\""]),
    ("Bildirimlerimi gösterir misin", &["show notifications", "done \"Bildirimlerin açık.\""]),
    ("Açık uygulamaları göster", &["show apps", "done \"Açık uygulamaların burada.\""]),
    ("Telefonu yeniden başlat", &["power restart"]),
    ("Telefonu yeniden başlatır mısın", &["power restart"]),
    ("Telefonu tamamen kapat", &["power off"]),
    ("Spotify uygulamasını sil", &["uninstall \"Spotify\""]),
    ("Spotify uygulamasını telefondan kaldır", &["uninstall \"Spotify\""]),
    ("Her şeyi kapat", &["close all"]),
    ("Uygulamaların hepsini kapat", &["close all"]),
    ("Telefonumdaki açık uygulamaları kapat", &["close all"]),
    ("Arka plandaki uygulamaları kapat", &["close all"]),
    ("Kalan uygulamaları kapat", &["close all"]),
    ("Ana ekranımdaki tüm uygulamaları kategorilere göre ayır ve paketle", &["icons"]),
    ("Uygulamalarımı kategorilere ayırır mısın", &["icons"]),
    ("Ana ekranımı eski haline getir", &["icons back"]),
    ("Spotify'ı kapatır mısın", &["close \"Spotify\""]),
];

/// Somebody has to think about these.
const OTHERS: [&str; 41] = [
    "Uygulamaları kapatma", "Uygulamaları kapattın mı", "Uygulamaları kapatmadan önce sor", "Uygulamaları kapat ve telefonu kilitle", "Uygulamaları sil", "Uygulamaları güncelle",
    "WhatsApp'ı kapatma", "WhatsApp'ı kapat ve Spotify'ı aç", "WhatsApp'ı ve Spotify'ı kapat", "WhatsApp'ı sil", "WhatsApp bildirimlerini kapat", "Saati kapat", "Telefonu kapat", "Kapıyı kapat", "Işıkları kapat", "Alarmı kapat",
    "Ali'yi kapat", "Bluetooth'u kapat", "Sesi açma", "Sesi aç mı", "Sesi kısık mı", "Alarmın sesini kıs", "Sesi yüzde kaç", "Sesi yüzde yüz elli yap", "Sesli mesaj aç", "Sesi aç ve müziği durdur",
    "Parlaklık kaç", "Parlaklığı kim artırdı", "Müziği durdurma", "Müzik aç", "Müziği ne zaman durdurdun", "Karanlık mod açık mı", "Karanlık modu akşam 8'de aç", "Ekran görüntüsünü sil", "Ekran görüntüsünü Ali'ye gönder", "Ekran kaydı al",
    "Bildirimleri kapat", "Haritayı kapat", "Telefonu ne zaman yeniden başlattım", "Telefonu kilitleme", "Uygulamasını kapat",
];

#[test]
fn plain_requests_need_no_thought() {
    let catalog = installed();
    for (said, lines) in ASKED {
        let expected: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
        assert_eq!(abilities::known(said, &[], &catalog), Some(expected), "{said}");
    }
}

#[test]
fn what_only_sounds_like_it_is_thought_about() {
    for said in OTHERS {
        assert_eq!(abilities::known(said, &[], &installed()), None, "{said}");
    }
}

fn lines(said: &str) -> Vec<String> {
    abilities::known(said, &[], &phone::catalog()).unwrap_or_else(|| panic!("nobody has to think about {said}"))
}

/// Does it without a thought, and tells what the owner hears and how often somebody was asked whether he wants it.
async fn done(world: &World, said: &str) -> (Outcome, usize) {
    let mut team = Team::new(&["fail \"nobody asked\""], &["asked"]);
    let report = carry_out(world, said, lines(said), &mut team).await;
    assert_eq!(report.thoughts, 0, "{said}: {report:?}");
    (report.outcome, team.judge.mind.asked.len())
}

fn told(text: &str) -> Outcome {
    Outcome::Done(text.to_owned())
}

#[tokio::test(start_paused = true)]
async fn all_apps_are_closed_but_our_own() {
    let world = World::new();
    world.open(&[NOTES, MAPS, CHATS, "com.apple.weather", "com.apple.mobilecal", "com.apple.reminders", "com.apple.AppStore", OWN]);
    assert_eq!(done(&world, "Telefondaki uygulamaları kapat").await, (told("7 uygulamayı kapattım."), 0));
    assert_eq!(world.apps(), (HOME.to_owned(), vec![OWN.to_owned()]));
    assert_eq!(done(&world, "Tüm uygulamaları kapat").await.0, told("Açık uygulama yoktu."));
}

#[tokio::test(start_paused = true)]
async fn one_app_is_closed_wherever_it_lies() {
    let world = World::new();
    world.open(&[NOTES, MAPS, "com.apple.weather", "com.apple.mobilecal", "com.apple.reminders", CHATS]);
    // the notes are the last of six cards, and he was in another app
    assert_eq!(done(&world, "mobilenotes uygulamasını kapat").await.0, told("mobilenotes kapandı."));
    assert_eq!((world.apps().0.as_str(), world.apps().1.contains(&NOTES.to_owned())), (CHATS, false));
    assert_eq!(done(&world, "mobilenotes uygulamasını kapat").await.0, told("mobilenotes zaten kapalıydı."));
    // the one he was in leaves him on the home screen
    assert_eq!(done(&world, "WhatsApp'ı kapat").await.0, told("WhatsApp kapandı."));
    assert_eq!(world.apps().0, HOME);
}

#[tokio::test(start_paused = true)]
async fn some_stay_open_if_he_says_so() {
    let world = World::new();
    world.open(&[NOTES, MAPS, CHATS]);
    assert_eq!(done(&world, "WhatsApp dışındaki tüm uygulamaları kapat").await.0, told("2 uygulamayı kapattım."));
    assert_eq!(world.apps().1, [CHATS]);
}

#[tokio::test(start_paused = true)]
async fn the_phone_is_only_told_and_not_looked_at() {
    let world = World::new();
    for (said, text, fact) in [
        ("Sesi yüzde 50 yap", "Ses yüzde 50.", "komut: Press([(VolumeDown, 16), (VolumeUp, 8)])"),
        ("Telefonu kilitle", "Kilitledim.", "komut: Lock"),
        ("Ekran görüntüsü al", "Ekran görüntüsünü aldım.", "komut: Screenshot"),
        ("Karanlık modu aç", "Karanlık görünüm açık.", "komut: Dark(true)"),
        ("Müziği durdur", "Durdurdum.", "komut: Press([(Pause, 1)])"),
    ] {
        assert_eq!(done(&world, said).await, (told(text), 0), "{said}");
        assert_eq!(world.facts().last().map(String::as_str), Some(fact), "{said}");
    }
}

/// The Mac loses the phone, so he is asked whatever the judge thinks, and nothing happens without his yes.
#[tokio::test(start_paused = true)]
async fn the_phone_starts_anew_only_if_the_owner_agrees() {
    let said = "Telefonu yeniden başlat";
    for (is_given, expected) in [(true, vec!["komut: Restart".to_owned()]), (false, Vec::new())] {
        let world = World::new();
        let mut team = Team::new(&["fail \"olmadı\""], &["asked"]);
        let (ask, mut questions) = mpsc::unbounded_channel();
        let answering = tokio::spawn(async move {
            let (card, reply): (freefall::consent::Inquiry, tokio::sync::oneshot::Sender<bool>) = questions.recv().await.expect("a question");
            reply.send(is_given).expect("somebody waits");
            card.content
        });
        team.owner = Some(ask);
        carry_out(&world, said, lines(said), &mut team).await;
        assert_eq!((answering.await.expect("no panic").as_str(), world.facts()), ("Telefonu yeniden başlat", expected));
    }
}

/// A line of the model is as good as a sentence of the owner's.
#[tokio::test(start_paused = true)]
async fn the_model_has_the_same_done() {
    let world = World::new();
    world.open(&[NOTES, MAPS]);
    let report = carry_out(&world, "Haritayı kapat, sesi de kıs", Vec::new(), &mut Team::new(&["close \"Maps\"", "sound down"], &["asked"])).await;
    assert_eq!((report.outcome, report.thoughts), (told("Maps kapandı. Sesi kıstım."), 1));
    assert_eq!(world.apps().1, [NOTES]);
}

/// What lies where, by the names below the icons.
fn home(world: &World) -> String {
    Layout::read(&world.home()).expect("a home screen").described(&[])
}

const FIRST: &str = "dock: Telefon, Safari\npage 1: a widget, WhatsApp, Mesajlar, Spotify, YouTube, Netflix\npage 2: Notlar, Takvim, Banka, Harita";

/// The model is told what lies where before it is asked for the first time, and has it all sorted with one line.
#[tokio::test(start_paused = true)]
async fn the_home_screen_is_sorted_and_can_be_as_it_was() {
    let (world, said) = (World::new(), "Ana ekranımdaki tüm uygulamaları kategorilere göre ayır ve paketle");
    assert_eq!((lines(said), home(&world).as_str()), (vec!["icons".to_owned()], FIRST));
    let mut team = Team::new(&["icons \"İletişim\" (\"WhatsApp\" \"Mesajlar\") \"Eğlence\" (\"Spotify\" \"YouTube\" \"Netflix\") \"Günlük\" (\"Notlar\" \"Takvim\" \"Banka\" \"Harita\" \"Bilinmeyen\")"], &["asked"]);
    let report = carry_out(&world, said, lines(said), &mut team).await;
    assert_eq!((report.outcome, report.thoughts), (told("Ana ekranını 3 klasöre ayırdım. Beğenmezsen “ana ekranı geri al” de. Bulamadıklarım: Bilinmeyen."), 1));
    assert!(team.claude.asked[0].contains(FIRST) && team.claude.asked[0].contains("only in the App Library: Kitap"), "{}", team.claude.asked[0]);
    assert_eq!(home(&world), "dock: Telefon, Safari\npage 1: a widget, folder \"İletişim\" (WhatsApp, Mesajlar), folder \"Eğlence\" (Spotify, YouTube, Netflix), folder \"Günlük\" (Notlar, Takvim, Banka, Harita)");
    assert_eq!(world.apps().0, HOME);

    let back = carry_out(&world, "Ana ekranı geri al", lines("Ana ekranı geri al"), &mut team).await;
    assert_eq!((back.outcome, back.thoughts, home(&world).as_str()), (told("Ana ekranın eski haline döndü."), 0, FIRST));
    // there is nothing more to undo, which the model has to say
    let mut team = Team { claude: Team::new(&["fail \"Geri alınacak bir şey yok.\""], &[]).claude, ..team };
    assert_eq!(carry_out(&world, "Ana ekranı geri al", lines("Ana ekranı geri al"), &mut team).await.outcome, Outcome::Failed("Geri alınacak bir şey yok.".into()));
}
