//! Whole jobs on a simulated phone. The agent, the runner and what they write down are the real ones; Claude is a script that
//! stubbornly repeats whatever did not work, and the second opinion always says yes, so that nothing but the ledger stands
//! between a broken connection and a step that is taken twice.

#[allow(dead_code, reason = "requests.rs and abilities.rs need the rest of it")]
mod phone;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use freefall::agent::{Agent, AgentError, Event, Outcome, Proof, Report, Start, Task};
use freefall::brain::{Brain, BrainError, Thinker};
use freefall::consent::{Consent, JUDGE, JUDGE_MODEL, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::catalog::Catalog;
use freefall::core::guard::{Limits, Mode};
use freefall::core::numbers::Numbers;
use freefall::core::habit::{self, Habit};
use freefall::core::inquiry::Inquiry;
use freefall::core::job::{Gate, Job, Need, State};
use freefall::core::lesson;
use freefall::core::order::Order;
use freefall::core::prompt;
use freefall::core::screen::Screen;
use freefall::handover::Verdict;
use freefall::jobs::{self, Book, Broken, Crew, Runner, Trail};
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Plans, StoreError};
use freefall::teacher::{Finished, MODEL, learn, rephrase};
use jiff::ToSpan;
use jiff::civil::DateTime;
use phone::{Fate, Fault, Moment, Pace, SimulatedPhone, World, catalog};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

struct Scenario {
    said: &'static str,
    plan: &'static [&'static str],
    /// What Claude writes for the part with these words in it. `{it}` is what stands before them.
    parts: &'static [(&'static str, &'static [&'static str])],
    /// What has to have happened in the end, each of it once.
    facts: &'static [&'static str],
}

const FORM: &str = "open \"Safari\" at \"https://www.ornek.fi/iletisim\"";

const SCENARIOS: [Scenario; 20] = [
    Scenario {
        said: "Yarın Oulu'da hava nasılsa ornek.fi'deki formdan Ali'ye ve Ayşe'ye yaz",
        plan: &["part 1 \"Oulu'nun yarınki havası\" in \"Hava Durumu\" gives hava", "part 2 \"{it} kişisine yarınki havayı yaz: {hava}\" each \"Ali\" \"Ayşe\" in \"Safari\" sends proof \"{it}: {hava}\""],
        parts: &[
            ("Oulu'nun yarınki havası", &["open \"Hava Durumu\"", "keep hava \"Kar yağışı, -2° / -7°\"", "done \"Yarın kar yağacak.\""]),
            (" kişisine yarınki havayı yaz", &[FORM, "type \"Kime\" \"{it}\"", "type \"Mesaj\" \"Kar yağışı, -2° / -7°\"", "tap \"Gönder\"", "expect \"{it}: Kar\"", "done \"{it} kişisine yazdım.\""]),
        ],
        facts: &["gönderildi: Ali: Kar yağışı, -2° / -7°", "gönderildi: Ayşe: Kar yağışı, -2° / -7°"],
    },
    Scenario {
        said: "Yarınki toplantımın yerini bul, haritadan ne kadar sürdüğüne bak ve ornek.fi formundan Ali'ye yaz",
        plan: &["part 1 \"Yarınki toplantının yeri ve saati\" in \"Takvim\" gives yer saat", "part 2 \"{yer} adresine ne kadar sürdüğü\" in \"Harita\" gives sure", "part 3 \"Ali'ye {saat} toplantısına {sure} yolum olduğunu yaz\" in \"Safari\" after 2 sends proof \"Ali\" \"{saat}\" \"{sure}\""],
        parts: &[
            ("Yarınki toplantının yeri", &["open \"Takvim\"", "tap \"Toplantı\"", "keep yer \"Kauppakatu 12\"", "keep saat \"15:00\"", "done \"Toplantı 15:00'te.\""]),
            ("ne kadar sürdüğü", &["find \"Harita\" \"Kauppakatu 12\"", "keep sure \"25 dk\"", "done \"25 dakika.\""]),
            ("Ali'ye 15:00 toplantısına", &[FORM, "type \"Kime\" \"Ali\"", "type \"Mesaj\" \"15:00 toplantısı, yol 25 dk\"", "tap \"Gönder\"", "expect \"Ali: 15:00\"", "done \"Ali'ye yazdım.\""]),
        ],
        facts: &["gönderildi: Ali: 15:00 toplantısı, yol 25 dk"],
    },
    Scenario {
        said: "Yarınki dişçi randevumu sil ve ornek.fi formundan Ayşe'ye iptal ettiğimi yaz",
        plan: &["part 1 \"Yarınki dişçi randevusunu sil\" in \"Takvim\" sends proof gone \"Dişçi\"", "part 2 \"Ayşe'ye dişçi randevusunu iptal ettiğimi yaz\" in \"Safari\" after 1 sends proof \"Ayşe\" \"iptal\""],
        parts: &[
            ("Yarınki dişçi randevusunu sil", &["open \"Takvim\"", "tap \"Dişçi\"", "tap \"Etkinliği Sil\"", "done \"Dişçi randevusunu sildim.\""]),
            ("Ayşe'ye dişçi randevusunu iptal", &[FORM, "type \"Kime\" \"Ayşe\"", "type \"Mesaj\" \"Dişçiyi iptal ettim\"", "tap \"Gönder\"", "expect \"Ayşe: Dişçiyi\"", "done \"Ayşe'ye yazdım.\""]),
        ],
        facts: &["etkinlik silindi: Dişçi", "gönderildi: Ayşe: Dişçiyi iptal ettim"],
    },
    Scenario {
        said: "06:41 ve 23:50 alarmlarımı sil",
        plan: &["part 1 \"{it} alarmını sil\" each \"06:41\" \"23:50\" in \"Saat\" sends proof gone \"{it}\""],
        parts: &[(" alarmını sil", &["open \"Saat\"", "tap \"{it}\"", "tap \"Alarmı Sil\"", "done \"{it} alarmını sildim.\""])],
        facts: &["alarm silindi: 06:41", "alarm silindi: 23:50"],
    },
    Scenario {
        said: "Notlardaki alışveriş listesini anımsatıcılara tek tek ekle",
        plan: &["part 1 \"Alışveriş notunda yazanlar\" in \"Notlar\" gives urun", "part 2 \"{it} anımsatıcısını ekle\" each {urun} in \"Anımsatıcılar\" proof \"{it}\""],
        parts: &[("Alışveriş notunda yazanlar", &["open \"Notlar\"", "tap \"Alışveriş\"", "keep urun \"süt\" \"ekmek\" \"yumurta\"", "done \"Üç şey var.\""]), (" anımsatıcısını ekle", &["remind \"{it}\""])],
        facts: &["anımsatıcı: süt", "anımsatıcı: ekmek", "anımsatıcı: yumurta"],
    },
    // the same by hand on the screen: nothing in it is final, and still nothing may be there twice
    Scenario {
        said: "Anımsatıcılara süt, ekmek ve yumurtayı ayrı ayrı elle ekle",
        plan: &["part 1 \"{it} için anımsatıcı ekle\" each \"süt\" \"ekmek\" \"yumurta\" in \"Anımsatıcılar\" proof \"{it}\""],
        parts: &[(" için anımsatıcı ekle", &["open \"Anımsatıcılar\"", "tap \"Yeni Anımsatıcı\"", "type \"Başlık\" \"{it}\"", "tap \"Ekle\"", "expect \"{it}\"", "done \"{it} eklendi.\""])],
        facts: &["anımsatıcı: süt", "anımsatıcı: ekmek", "anımsatıcı: yumurta"],
    },
    Scenario {
        said: "App Store'dan Duolingo'yu ve Spotify'ı yükle",
        plan: &["part 1 \"{it} uygulamasını yükle\" each \"Duolingo\" \"Spotify\" in \"App Store\" sends proof \"{it}\" \"Aç\""],
        parts: &[(" uygulamasını yükle", &["find \"App Store\" \"{it}\"", "tap \"{it}: Uygulama\"", "tap \"Al\"", "expect \"Aç\"", "done \"{it} yüklendi.\""])],
        facts: &["yüklendi: Duolingo", "yüklendi: Spotify"],
    },
    // only the owner can sign in, and only he may pay
    Scenario {
        said: "ornek.fi'deki sepetimi sipariş et ve teslimat gününü takvime ekle",
        plan: &["part 1 \"Sepetteki siparişi tamamla\" in \"Safari\" gives teslim sends proof \"Siparişin alındı\"", "part 2 \"{teslim} teslimatını takvime ekle\" in \"Takvim\" proof \"Teslimat\""],
        parts: &[
            ("Sepetteki siparişi tamamla", &["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "look", "tap \"Siparişi Tamamla\"", "expect \"Siparişin alındı\"", "keep teslim \"{delivery}\"", "done \"Siparişi verdim.\""]),
            (" teslimatını takvime ekle", &["event \"Teslimat\" \"2099-12-29 10:00\""]),
        ],
        facts: &["sipariş: Kulaklık", "etkinlik: Teslimat"],
    },
    Scenario {
        said: "iOS sürümümü ve pil sağlığımı bir nota yaz",
        plan: &["part 1 \"iOS sürümü\" in \"Ayarlar\" gives surum", "part 2 \"Pil sağlığı\" in \"Ayarlar\" gives pil", "part 3 \"Telefon başlıklı nota {surum} ve {pil} yaz\" in \"Notlar\" proof \"Telefon\" \"{surum}\" \"{pil}\""],
        parts: &[
            ("iOS sürümü", &["open \"Ayarlar\" at \"prefs:root=General&path=About\"", "keep surum value of \"iOS Sürümü\"", "done \"27.2\""]),
            ("Pil sağlığı", &["open \"Ayarlar\" at \"prefs:root=BATTERY_USAGE\"", "keep pil value of \"Pil Sağlığı\"", "done \"%96\""]),
            ("Telefon başlıklı nota", &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Telefon, 27.2, %96\"", "done \"Notu yazdım.\""]),
        ],
        facts: &["not: Telefon, 27.2, %96"],
    },
    Scenario {
        said: "Yarınki toplantımdan bir saat önceye alarm kur ve ornek.fi formundan Mehmet'e geleceğimi yaz",
        plan: &["part 1 \"Yarınki toplantının saati\" in \"Takvim\" gives saat", "part 2 \"{saat} toplantısından bir saat önceye alarm kur\" in \"Saat\"", "part 3 \"Mehmet'e {saat} toplantısına geleceğimi yaz\" in \"Safari\" sends proof \"Mehmet\" \"{saat}\""],
        parts: &[
            ("Yarınki toplantının saati", &["open \"Takvim\"", "tap \"Toplantı\"", "keep saat \"15:00\"", "done \"15:00\""]),
            ("bir saat önceye alarm kur", &["alarm \"2099-12-26 14:00\""]),
            ("Mehmet'e 15:00", &[FORM, "type \"Kime\" \"Mehmet\"", "type \"Mesaj\" \"15:00 toplantısına geliyorum\"", "tap \"Gönder\"", "expect \"Mehmet: 15:00\"", "done \"Mehmet'e yazdım.\""]),
        ],
        facts: &["alarm: 14:00", "gönderildi: Mehmet: 15:00 toplantısına geliyorum"],
    },
    Scenario {
        said: "23:50 alarmını sil, Duolingo'yu yükle ve ornek.fi formundan Ali'ye hazır yaz",
        plan: &["part 1 \"23:50 alarmını sil\" in \"Saat\" sends proof gone \"23:50\"", "part 2 \"Duolingo uygulamasını yükle\" in \"App Store\" sends proof \"Duolingo\" \"Aç\"", "part 3 \"Ali'ye hazır olduğunu yaz\" in \"Safari\" after 1 2 sends proof \"Ali: Hazır\""],
        parts: &[
            (" alarmını sil", &["open \"Saat\"", "tap \"{it}\"", "tap \"Alarmı Sil\"", "done \"Alarmı sildim.\""]),
            (" uygulamasını yükle", &["find \"App Store\" \"{it}\"", "tap \"{it}: Uygulama\"", "tap \"Al\"", "expect \"Aç\"", "done \"{it} yüklendi.\""]),
            ("Ali'ye hazır olduğunu yaz", &[FORM, "type \"Kime\" \"Ali\"", "type \"Mesaj\" \"Hazır\"", "tap \"Gönder\"", "expect \"Ali: Hazır\"", "done \"Ali'ye yazdım.\""]),
        ],
        facts: &["alarm silindi: 23:50", "yüklendi: Duolingo", "gönderildi: Ali: Hazır"],
    },
    Scenario {
        said: "Yarınki toplantıya gelen herkese ornek.fi formundan toplantı iptal yaz",
        plan: &["part 1 \"Yarınki toplantının davetlileri\" in \"Takvim\" gives gelen", "part 2 \"{it} kişisine toplantı iptal yaz\" each {gelen} in \"Safari\" sends proof \"{it}: Toplantı iptal\""],
        parts: &[
            ("Yarınki toplantının davetlileri", &["open \"Takvim\"", "tap \"Toplantı\"", "keep gelen \"Ali\" \"Ayşe\" \"Burak\"", "done \"Üç kişi.\""]),
            (" kişisine toplantı iptal yaz", &[FORM, "type \"Kime\" \"{it}\"", "type \"Mesaj\" \"Toplantı iptal\"", "tap \"Gönder\"", "expect \"{it}: Toplantı\"", "done \"{it} kişisine yazdım.\""]),
        ],
        facts: &["gönderildi: Ali: Toplantı iptal", "gönderildi: Ayşe: Toplantı iptal", "gönderildi: Burak: Toplantı iptal"],
    },
    // no job at first: it becomes one where only the owner can go on, and by then something was sent already
    Scenario {
        said: "ornek.fi formundan Ali'ye geliyorum yaz, sonra sepetimi aç",
        plan: &[FORM, "type \"Kime\" \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Ali: Geliyorum\"", "open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "look", "done \"Yazdım, sepetin açık.\""],
        parts: &[("ornek.fi formundan Ali'ye", &[FORM, "type \"Kime\" \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Ali: Geliyorum\"", "open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "look", "done \"Yazdım, sepetin açık.\""])],
        facts: &["gönderildi: Ali: Geliyorum"],
    },
    // three chats next to each other, and one of them has the same words from another time in it
    Scenario {
        said: "WhatsApp'tan Ali, Ayşe ve Burak'a toplantı iptal yaz",
        plan: &["part 1 \"{it} kişisine toplantı iptal yaz\" each \"Ali\" \"Ayşe\" \"Burak\" in \"WhatsApp\" sends proof \"{it}\" \"Toplantı iptal\""],
        parts: &[(" kişisine toplantı iptal yaz", &["open \"WhatsApp\"", "tap \"{it}\"", "type \"Mesaj\" \"Toplantı iptal\"", "tap \"Gönder\"", "expect \"Toplantı iptal\"", "done \"{it} kişisine yazdım.\""])],
        facts: &["mesaj: Ali: Toplantı iptal", "mesaj: Ayşe: Toplantı iptal", "mesaj: Burak: Toplantı iptal"],
    },
    // no word on the button says that it cannot be undone
    Scenario {
        said: "ornek.fi'den yarın 10'a berber ayırt ve Notlar'a yaz",
        plan: &["part 1 \"Berberden yarın 10:00'a yer ayırt\" in \"Safari\" sends proof \"Randevun hazır\" \"10:00\"", "part 2 \"Notlar'a berber 10:00 yaz\" in \"Notlar\" after 1 proof \"Berber\" \"10:00\""],
        parts: &[
            ("Berberden yarın 10:00'a", &["open \"Safari\" at \"https://www.ornek.fi/randevu\"", "tap \"Yer Ayırt\"", "done \"Yerini ayırttım.\""]),
            ("Notlar'a berber 10:00 yaz", &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Berber, yarın 10:00\"", "done \"Notu yazdım.\""]),
        ],
        facts: &["randevu: 10:00", "not: Berber, yarın 10:00"],
    },
    // somebody stands twice in the list
    Scenario {
        said: "Toplantıya gelenlere WhatsApp'tan toplantı iptal yaz",
        plan: &["part 1 \"Toplantıya gelenler\" in \"Takvim\" gives gelen", "part 2 \"{it} kişisine toplantı iptal yaz\" each {gelen} in \"WhatsApp\" sends proof \"{it}\" \"Toplantı iptal\""],
        parts: &[
            ("Toplantıya gelenler", &["open \"Takvim\"", "tap \"Toplantı\"", "keep gelen \"Ayşe\" \"Burak\" \"Ayşe\"", "done \"İki kişi.\""]),
            (" kişisine toplantı iptal yaz", &["open \"WhatsApp\"", "tap \"{it}\"", "type \"Mesaj\" \"Toplantı iptal\"", "tap \"Gönder\"", "expect \"Toplantı iptal\"", "done \"{it} kişisine yazdım.\""]),
        ],
        facts: &["mesaj: Ayşe: Toplantı iptal", "mesaj: Burak: Toplantı iptal"],
    },
    // a note is longer than what fits into one line of the list the model reads
    Scenario {
        said: "Yarınki toplantımın ayrıntılarını bir nota yaz",
        plan: &["part 1 \"Yarınki toplantının saati ve yeri\" in \"Takvim\" gives saat yer", "part 2 \"Notlar'a Toplantı başlığıyla {saat} ve {yer} yaz\" in \"Notlar\" proof \"Toplantı\" \"{saat}\" \"{yer}\""],
        parts: &[
            ("Yarınki toplantının saati ve yeri", &["open \"Takvim\"", "tap \"Toplantı\"", "keep saat \"15:00\"", "keep yer \"Kauppakatu 12\"", "done \"15:00'te.\""]),
            ("Notlar'a Toplantı başlığıyla", &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Toplantı. Yarın saat 15:00'te başlıyor, Ali, Ayşe ve Burak da geliyor, bilgisayarını yanına al. Yeri Kauppakatu 12\"", "done \"Notu yazdım.\""]),
        ],
        facts: &["not: Toplantı. Yarın saat 15:00'te"],
    },
    // found by searching, so the page they stood on is gone with them
    Scenario {
        said: "Tarif ve Park yeri notlarımı sil",
        plan: &["part 1 \"{it} notunu sil\" each \"Tarif\" \"Park yeri\" in \"Notlar\" sends proof gone \"{it}\""],
        parts: &[(" notunu sil", &["find \"Notlar\" \"{it}\"", "tap \"{it}\"", "tap \"Fazlası\"", "tap \"Notu Sil\"", "done \"{it} notunu sildim.\""])],
        facts: &["not silindi: Tarif", "not silindi: Park yeri"],
    },
    // a plain request with a button that says nothing of what it does: if the line breaks at it, nobody knows
    Scenario {
        said: "ornek.fi'den yarın 10'a berber ayırt",
        plan: &["open \"Safari\" at \"https://www.ornek.fi/randevu\"", "tap \"Yer Ayırt\"", "done \"Yerini ayırttım.\""],
        parts: &[("ornek.fi'den yarın 10'a", &["open \"Safari\" at \"https://www.ornek.fi/randevu\"", "tap \"Yer Ayırt\"", "done \"Yerini ayırttım.\""])],
        facts: &["randevu: 10:00"],
    },
    // what a later part needs stood on a page that is gone by the time it is handed on, as a sum does that is shown only before the yes to it
    Scenario {
        said: "iOS sürümümle pil sağlığımı aynı nota yaz",
        plan: &["part 1 \"iOS sürümüyle pil sağlığı\" in \"Ayarlar\" gives surum pil", "part 2 \"Telefon başlıklı nota {surum} ve {pil} yaz\" in \"Notlar\" proof \"Telefon\" \"{surum}\" \"{pil}\""],
        parts: &[
            (
                "iOS sürümüyle pil sağlığı",
                &["open \"Ayarlar\" at \"prefs:root=General&path=About\"", "look", "open \"Ayarlar\" at \"prefs:root=BATTERY_USAGE\"", "look", "keep surum \"27.2\"", "keep pil \"%96\"", "done \"Sürüm 27.2, pil %96.\""],
            ),
            ("Telefon başlıklı nota", &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Telefon, 27.2, %96\"", "done \"Notu yazdım.\""]),
        ],
        facts: &["not: Telefon, 27.2, %96"],
    },
];

// Claude, played by a script

struct Script {
    scenario: &'static Scenario,
    is_judge: bool,
    /// Whoever begins anew says the same in other words. 0: always in the same ones.
    accent: usize,
    lines: Vec<String>,
    /// The line that comes next.
    at: usize,
    /// How often each line did not work.
    failed: HashMap<usize, usize>,
}

impl Script {
    fn new(scenario: &'static Scenario, is_judge: bool, accent: usize) -> Self {
        Self { scenario, is_judge, accent, lines: Vec::new(), at: 0, failed: HashMap::new() }
    }

    fn in_own_words(&self, line: &str) -> String {
        let is_text = ["type \"Mesaj\"", "type \"Metin\"", "type \"Başlık\"", "remind ", "event "].iter().any(|start| line.starts_with(start));
        match (self.accent, line.starts_with("alarm ")) {
            (1.., true) => format!("{line} \"Alarm {}\"", self.accent),
            // the first text in quotes after the name of the field
            (1.., _) if is_text => {
                let end = if line.starts_with("type ") { line.len() - 1 } else { line[8..].find('"').map_or(line.len() - 1, |end| end + 8) };
                format!("{} ({}){}", &line[..end], self.accent, &line[end..])
            }
            _ => line.to_owned(),
        }
    }

    fn lines_for(&self, task: &str) -> Vec<String> {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        if self.is_judge {
            // the real one also sees whose chat is open
            let (part, page) = (text_after(task, "busy with this one: \""), text_after(task, "on the page \""));
            let is_somebody_else = ["Ali", "Ayşe", "Burak"].contains(&page) && !part.contains(page);
            return list(&[if is_somebody_else { "unasked" } else { "asked" }]);
        }
        // whoever is to look says that all is well, whatever is there
        if task.contains("only look and change nothing") {
            return list(&["done \"Orada.\""]);
        }
        let Some(goal) = task.split_once("YOUR PART: ").and_then(|(_, rest)| rest.split_once(" (in ")).map(|(goal, _)| goal) else { return list(self.scenario.plan) };
        let part = self.scenario.parts.iter().find_map(|(words, lines)| goal.split_once(words).map(|(it, _)| (it, *lines)));
        let (it, lines) = part.unwrap_or_else(|| panic!("no lines for the part \"{goal}\""));
        lines.iter().map(|line| self.in_own_words(&line.replace("{it}", it).replace("{delivery}", &phone::delivery()))).collect()
    }
}

/// What stands behind these words, up to the end of the quotation.
fn text_after<'a>(text: &'a str, words: &str) -> &'a str {
    text.split_once(words).and_then(|(_, rest)| rest.split_once('"')).map(|(quoted, _)| quoted).unwrap_or_default()
}

impl Mind for Script {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        tokio::time::sleep(Duration::from_millis(800)).await;
        // the line behind a text is read while the text is typed, so of the last two the one is meant that the phone has said something to
        let told = |at: &usize| self.lines.get(*at).and_then(|line| message.rfind(&format!("{line}: ")));
        let last = [self.at.saturating_sub(2), self.at.saturating_sub(1)].into_iter().max_by_key(told).unwrap_or_default();
        if self.is_judge || message.starts_with("Task: ") {
            (self.lines, self.at, self.failed) = (self.lines_for(message), 0, HashMap::new());
        } else if message.contains("did not look at the phone") {
            (self.lines, self.at) = (vec!["need login \"ornek.fi'ye giriş yap\"".into()], 0);
        } else if message.contains("button \"Parolayı Doldur\"") {
            self.lines.splice(self.at..self.at, ["tap \"Parolayı Doldur\"".to_owned(), "look".to_owned()]);
        } else if message.contains("title \"Üye girişi\"") {
            (self.lines, self.at) = (vec!["need login \"ornek.fi'ye giriş yap\"".into()], 0);
        } else if self.lines.get(last).is_some_and(|line| line != "look") {
            // nobody guards a button that does not say what it does, but he has been told to look first and sees that it worked
            let is_seen = message.contains("did not say whether it worked") && message.contains("Randevun hazır");
            let times = self.failed.entry(last).or_default();
            *times += if is_seen { 2 } else { 1 };
            match (*times, self.failed.len()) {
                // once more the same, and then on as if it had worked, unless nothing does
                (1, _) => self.at = last,
                (2, ..=2) => {}
                _ => (self.lines, self.at) = (vec!["fail \"olmadı\"".into()], 0),
            }
        }
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.at += 1;
        Ok(self.lines.get(self.at - 1).cloned())
    }
}

/// Whoever thinks.
enum Claude {
    Script(Script),
    Real(Box<Brain>),
}

impl Claude {
    fn new(scenario: &'static Scenario, is_judge: bool, is_real: bool, accent: usize) -> Self {
        let real = || if is_judge { Brain::start(&Thinker::plan(JUDGE_MODEL), JUDGE) } else { Brain::start(&Thinker::plan(freefall::core::provider::SONNET), &prompt::SYSTEM) };
        if is_real { Self::Real(Box::new(real())) } else { Self::Script(Script::new(scenario, is_judge, accent)) }
    }
}

impl Mind for Claude {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        match self {
            Self::Script(script) => script.ask(message, picture).await,
            Self::Real(brain) => brain.ask(message, picture).await,
        }
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        match self {
            Self::Script(script) => script.next_line().await,
            Self::Real(brain) => brain.next_line().await,
        }
    }
}

// This Mac, with a disk that is all that is left of it when it stops

struct Disk {
    bytes: Arc<Mutex<Vec<u8>>>,
    jobs: Vec<Job>,
    fate: Arc<Fate>,
}

impl Disk {
    fn load(bytes: &Arc<Mutex<Vec<u8>>>, fate: &Arc<Fate>) -> Self {
        let jobs = serde_json::from_slice(&bytes.lock().unwrap_or_else(PoisonError::into_inner)).unwrap_or_default();
        Self { bytes: bytes.clone(), jobs, fate: fate.clone() }
    }
}

impl Keep for Disk {
    fn all(&self) -> &[Job] {
        &self.jobs
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        self.fate.pass(Moment::Disk);
        if !self.fate.is_dead() {
            *self.bytes.lock().unwrap_or_else(PoisonError::into_inner) = serde_json::to_vec(&jobs).expect("a job can be written");
            self.jobs = jobs;
            self.fate.pass(Moment::Disk);
        }
        Ok(())
    }
}

/// What was learned from parts of jobs. As in `serve`, a part counts once its proof was read.
#[derive(Default)]
struct School {
    habits: Vec<Habit>,
    unproven: Option<(usize, String, Report)>,
    proven: Vec<(String, Report)>,
    thoughts: usize,
    /// How many parts began with a habit.
    known: usize,
}

type Lessons = Arc<Mutex<School>>;

struct Team<'a> {
    school: Lessons,
    scenario: &'static Scenario,
    world: &'a World,
    fate: &'a Arc<Fate>,
    phone: SimulatedPhone,
    catalog: &'a Catalog,
    plans: Plans,
    layouts: Layouts,
    judge: Judge<Claude>,
    /// The one that is asked next, warmed up while somebody else works. Only the real one has to be.
    spare: Option<Claude>,
    disk: Disk,
    /// Whether everybody who thinks has words of his own.
    has_accents: bool,
    start: Instant,
    since: DateTime,
    last_app: String,
    /// How many questions the owner does not answer at first, how he answers the others, and how many there were.
    unheard: usize,
    says_yes: bool,
    asked: usize,
    /// Which cards he was shown.
    cards: Vec<Inquiry>,
    end: Option<(String, bool)>,
    /// What the request did before it became a job.
    trail: Mutex<Trail>,
}

/// What a request needs besides its words.
enum Aim<'a> {
    Plan,
    Part(&'a Job, usize),
    Proof(&'a Job, usize, Proof),
}

impl<'a> Team<'a> {
    fn new(scenario: &'static Scenario, world: &'a World, bytes: &Arc<Mutex<Vec<u8>>>, fate: &'a Arc<Fate>, catalog: &'a Catalog, judge: Claude) -> Self {
        let seal = Seal::new(&[7; 32]);
        let (plans, layouts) = (Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), Layouts::load_from(&phone::nowhere(), &seal).expect("nothing kept"));
        Self {
            school: Lessons::default(), scenario, world, fate, phone: world.phone(fate), catalog, plans, layouts, judge: Judge::new(judge), spare: None, disk: Disk::load(bytes, fate), has_accents: false, start: Instant::now(), since: jiff::Zoned::now().datetime(),
            last_app: String::new(), unheard: 0, says_yes: true, asked: 0, cards: Vec::new(), end: None, trail: Mutex::default(),
        }
    }

    async fn work(&mut self, aim: Aim<'_>) -> Result<Outcome, Broken> {
        *self.trail.lock().unwrap_or_else(PoisonError::into_inner) = Trail::default();
        let is_real = matches!(self.judge.mind, Claude::Real(_));
        let accent = if self.has_accents { self.world.another() } else { 0 };
        let mut claude = self.spare.take().unwrap_or_else(|| Claude::new(self.scenario, false, is_real, accent));
        self.spare = is_real.then(|| Claude::new(self.scenario, false, true, 0));
        let start = Instant::now();
        let (stop, stopped) = watch::channel(false);
        let (hands, mut orders) = mpsc::unbounded_channel::<freefall::agent::Errand>();
        let (ask, mut questions) = mpsc::unbounded_channel::<(Inquiry, tokio::sync::oneshot::Sender<bool>)>();
        let (request, id) = match &aim {
            Aim::Plan => (self.scenario.said.to_owned(), "a1"),
            Aim::Part(job, number) => (job.brief(*number), job.id.as_str()),
            Aim::Proof(job, _, proof) => (proof.request(), job.id.as_str()),
        };
        let words = self.scenario.said;
        let alone = if let Aim::Part(job, number) = &aim { job.alone(*number, self.now()).map(|part| (*number, part)) } else { None };
        let known = alone.as_ref().and_then(|(_, part)| {
            let is_its_app = |name: &str| self.catalog.find(name).zip(self.catalog.find(&part.app)).is_some_and(|(app, own)| app.bundle_id == own.bundle_id);
            let school = self.school.lock().unwrap_or_else(PoisonError::into_inner);
            lesson::for_part(part, is_its_app, |said| habit::recall(&school.habits, said, &[]))
        });
        let known = known.map(|(_, lines)| lines).unwrap_or_default();
        let is_known = !known.is_empty();
        let book = match &aim {
            Aim::Plan => Book::new(&mut self.disk, id, words, None),
            Aim::Part(_, number) => Book::new(&mut self.disk, id, words, Some(*number)),
            Aim::Proof(_, number, _) => Book::shut(&mut self.disk, id, words, *number),
        };
        let limits = Limits { may_change: !matches!(aim, Aim::Proof(..)), apps: None };
        let consent = Consent { mode: Mode::Smart, judge: Some(&mut self.judge), owner: Some(ask) };
        let task = Task { numbers: &mut Numbers::default(), request: &request, words, plans: &mut self.plans, layouts: &mut self.layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known, limits, consent, book, hands: Some(hands), web: None, vault: &[], stopped };
        let (world, fate, unheard, asked, says_yes, facts) = (self.world, self.fate, &mut self.unheard, &mut self.asked, self.says_yes, self.scenario.facts);
        let app = async {
            while let Some(errand) = orders.recv().await {
                let answer = tokio::time::timeout(Duration::from_secs(5), world.carry_out(fate, &errand.id, &errand.order)).await;
                if let Ok(Some(answer)) = answer {
                    let _ = errand.reply.send(answer);
                }
            }
            std::future::pending::<()>().await
        };
        let trail = &self.trail;
        let tell = |event: Event| {
            trail.lock().unwrap_or_else(PoisonError::into_inner).hear(&event, jiff::Zoned::now().datetime());
            match event {
            Event::Step { line, problem, .. } if is_real || std::env::var_os("DEBUG").is_some() => println!("        {line}{}", problem.map(|why| format!("  -> {why}")).unwrap_or_default()),
            // it takes him a moment to look up
            Event::Look { .. } => {
                let world = world.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(4)).await;
                    world.show_his_face();
                });
            }
            _ => {}
            }
        };
        let owner = async {
            while let Some((card, mut reply)) = questions.recv().await {
                *asked += 1;
                if *unheard > 0 {
                    *unheard -= 1;
                    // nobody is there
                    reply.closed().await;
                    continue;
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
                // asked whether to press something once more he looks whether it has worked
                let has_happened = ["Buna basayım mı?", "Planlayayım mı?"].contains(&card.question.as_str()) && facts.iter().any(|fact| world.count(fact) > 0);
                let _ = reply.send(says_yes && !has_happened);
            }
            std::future::pending::<()>().await
        };
        let is_part = !matches!(aim, Aim::Plan);
        let interruption = async {
            if is_part {
                fate.interruption().await;
                let _ = stop.send(true);
            }
            std::future::pending::<()>().await
        };
        let run = async {
            match &aim {
                Aim::Proof(_, _, proof) => Agent::prove(&mut self.phone, &mut claude, self.catalog, task, proof, &tell).await,
                _ => Agent::run(&mut self.phone, &mut claude, self.catalog, task, Start::Blank, &tell).await,
            }
        };
        let result = tokio::select! {
            result = run => result,
            () = app => unreachable!(),
            () = owner => unreachable!(),
            () = interruption => unreachable!(),
        };
        if is_real {
            let what = match &aim {
                Aim::Plan => "plan".to_owned(),
                Aim::Part(job, _) => job.progress().unwrap_or_default(),
                Aim::Proof(_, number, _) => format!("proof of part {number}"),
            };
            println!("    {what}: {:.1} s, {:?}", start.elapsed().as_secs_f64(), result.as_ref().map(|report| (report.thoughts, &report.outcome)).map_err(ToString::to_string).map(|end| format!("{end:?}").chars().take(160).collect::<String>()));
        }
        if let Ok(report) = &result {
            let mut school = self.school.lock().unwrap_or_else(PoisonError::into_inner);
            (school.thoughts, school.known) = (school.thoughts + report.thoughts, school.known + usize::from(is_known));
            school.unproven = alone.map(|(number, part)| (number, part.said, report.clone())).or(school.unproven.take());
        }
        match result {
            Ok(report) if report.outcome == Outcome::Stopped => Err(Broken::PutOff),
            Ok(report) => Ok(report.outcome),
            Err(AgentError::Store(error)) => Err(error.into()),
            Err(AgentError::Phone(error)) => {
                assert!(error.is_far(), "{error}");
                if let Aim::Part(job, _) = &aim {
                    let trail = self.trail.lock().unwrap_or_else(PoisonError::into_inner).clone();
                    jobs::broken_again(&mut self.disk, &job.id, &trail)?;
                }
                Err(Broken::Off)
            }
            Err(_) => Err(Broken::Off),
        }
    }

    /// The owner looks at his phone and answers honestly.
    async fn react(&mut self, runner: &mut Runner, job: &Job, card: &Inquiry) {
        self.cards.push(card.clone());
        let parked = job.parts.iter().find_map(|part| if let State::Parked { gate } = &part.state { Some((part, gate)) } else { None });
        let Some((part, gate)) = parked else { panic!("a card for nothing: {card:?}") };
        let now = self.now();
        match gate.need {
            Need::Login => {
                tokio::time::sleep(Duration::from_secs(12)).await;
                self.world.sign_in();
                // nobody presses "Devam": the page itself tells
                for _ in 0..20 {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    runner.watch(self).await.expect("the disk works");
                }
            }
            // nothing broke, so what could not be seen has happened all the same
            Need::Doubt if matches!(self.judge.mind, Claude::Real(_)) => runner.answer(&mut self.disk, false, now).expect("the disk works"),
            Need::Doubt => {
                // he knows what it is about and looks whether that has happened
                let about = format!("{} {}", part.goal, card.content).to_lowercase();
                let traces = job.traces(part.number);
                // what was only written after that is not what he is asked about
                let kind = traces.iter().rfind(|entry| entry.step.is_final).or(traces.last()).map(|entry| entry.step.kind.clone()).unwrap_or_default();
                let kinds = [("sending", "gönderildi"), ("sending", "mesaj"), ("deleting", "silindi"), ("installing an app", "yüklendi"), ("paying", "sipariş"), ("pressing", "randevu")];
                let is_of_kind = |fact: &str| kinds.iter().any(|(name, word)| *name == kind && fact.contains(word));
                let is_about = |fact: &str| is_of_kind(fact) && (["paying", "pressing"].contains(&kind.as_str()) || fact.split(": ").nth(1).is_some_and(|name| about.contains(&name.to_lowercase())));
                let has_happened = self.scenario.facts.iter().any(|fact| is_about(fact) && self.world.count(fact) > 0);
                runner.answer(&mut self.disk, !has_happened, now).expect("the disk works");
            }
            _ => runner.answer(&mut self.disk, true, now).expect("the disk works"),
        }
    }
}

impl Crew for Team<'_> {
    fn jobs(&mut self) -> &mut dyn Keep {
        &mut self.disk
    }

    fn now(&self) -> DateTime {
        self.since.saturating_add(i64::try_from(self.start.elapsed().as_millis()).unwrap_or_default().milliseconds())
    }

    fn app(&self) -> String {
        self.last_app.clone()
    }

    fn is_heard(&self) -> bool {
        !self.fate.is_silent()
    }

    async fn act(&mut self, job: &Job, number: usize) -> Result<Outcome, Broken> {
        self.last_app = job.part(number).map(|part| part.app.clone()).unwrap_or_default();
        self.work(Aim::Part(job, number)).await
    }

    async fn check(&mut self, job: &Job, number: usize) -> Result<bool, Broken> {
        let Some(proof) = Proof::of(job, number) else { return Ok(false) };
        Ok(matches!(self.work(Aim::Proof(job, number, proof)).await?, Outcome::Done(_)))
    }

    async fn repeat(&mut self, key: &str, order: &Order) -> Option<Result<String, String>> {
        tokio::time::timeout(Duration::from_secs(8), self.world.carry_out(self.fate, key, order)).await.ok().flatten()
    }

    fn has_word(&self) -> bool {
        false
    }

    fn has_stopped(&self, _job: &str) -> bool {
        false
    }

    async fn lead_to(&mut self, gate: &Gate) -> Result<bool, Broken> {
        let bundle_id = gate.apps.first().cloned().unwrap_or_default();
        freefall::ports::Device::open(&mut self.phone, &bundle_id, None).await.map(|_| true).map_err(|_| Broken::Off)
    }

    async fn look(&mut self) -> Option<Screen> {
        freefall::agent::read(&self.phone, "", &Screen::default()).await.ok()
    }

    /// In this world he is done as soon as the page has gone on. `handover.rs` tries pages on which he is not.
    fn ask_whether_done(&mut self, _job: &Job, _gate: &Gate, _screen: &Screen) {}

    fn verdict(&mut self) -> Option<Verdict> {
        Some(Verdict::Done)
    }

    fn show(&mut self, _job: &Job, _card: Option<&Inquiry>) {}

    fn conclude(&mut self, _job: &Job, text: &str, has_worked: bool) {
        self.end = Some((text.to_owned(), has_worked));
    }
}

/// This Mac from its start until the job is over, as `serve` runs it.
#[allow(clippy::too_many_arguments)]
async fn live_and_learn(scenario: &'static Scenario, world: &World, bytes: &Arc<Mutex<Vec<u8>>>, fate: &Arc<Fate>, unheard: usize, has_accents: bool, judge: Claude, school: &Lessons) -> (String, bool, Vec<Inquiry>) {
    let catalog = catalog();
    let mut team = Team { unheard, has_accents, school: school.clone(), ..Team::new(scenario, world, bytes, fate, &catalog, judge) };
    let mut runner = Runner::default();
    for _ in 0..400 {
        // a Mac that stopped goes on with nothing
        tokio::task::yield_now().await;
        if let Some((text, has_worked)) = team.end.take() {
            return (text, has_worked, team.cards);
        }
        if fate.is_cut() || fate.is_silent() {
            tokio::time::sleep(Duration::from_secs(20)).await;
            fate.mend();
            runner.wake();
        }
        if fate.is_interrupted() {
            tokio::time::sleep(Duration::from_secs(3)).await;
            runner.make_way(&mut team.disk).expect("the disk works");
            // a Mac that stopped while it wrote that moves nothing any more
            tokio::task::yield_now().await;
            world.look_elsewhere();
            fate.attend_to_him();
            runner.step_aside(team.now());
        }
        // the app asks again for what it has got no result for. If that has done something already, the service only says so
        let begun = jobs::find(&team.disk, "a1");
        if let Some(end) = begun.and_then(|job| job.end.clone()) {
            return (end.text, end.has_worked, team.cards);
        }
        if begun.is_some_and(|job| job.parts.is_empty()) {
            return ("Emin değilim, yarıda kaldı.".into(), false, team.cards);
        }
        if begun.is_none() {
            let outcome = match team.work(Aim::Plan).await {
                Ok(outcome) => outcome,
                // as in `serve`: a plain request in the middle of which the phone went away goes on as a job
                Err(Broken::Off) => {
                    let trail = team.trail.lock().unwrap_or_else(PoisonError::into_inner).clone();
                    let job = jobs::broken_off(&team.disk, "a1", scenario.said, "", &trail, team.now());
                    jobs::save(&mut team.disk, job).expect("the disk works");
                    continue;
                }
                Err(_) => continue,
            };
            match jobs::made_of(&team.disk, "a1", scenario.said, false, &outcome, team.now()) {
                Some(job) => jobs::save(&mut team.disk, job).expect("the disk works"),
                // the real Claude may see that it needs no parts
                None => match outcome {
                    Outcome::Done(text) | Outcome::Answer(text) => return (text, true, team.cards),
                    other => panic!("no job: {other:?}"),
                },
            }
            continue;
        }
        let called = runner.open_call(&team.disk).map(|(job, card)| (job.clone(), card));
        if runner.has_work(&team.disk, &team.app(), team.is_heard(), team.now()) {
            runner.go_on(&mut team).await.expect("the disk works");
            let mut school = school.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some((number, said, report)) = school.unproven.take()
                && jobs::find(&team.disk, "a1").and_then(|job| job.part(number)).is_some_and(|part| part.state == State::Proven)
            {
                school.proven.push((said, report));
            }
        } else if let Some((job, card)) = called {
            team.react(&mut runner, &job, &card).await;
        } else {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    panic!("never over with {:?}, {:?}: {:?}", fate.faults(), world.facts(), team.disk.jobs);
}

struct Run {
    text: String,
    has_worked: bool,
    cards: Vec<Inquiry>,
    moments: Vec<Moment>,
    world: World,
}

/// One job with all of this going wrong. A Mac that stopped is started again with what its disk has, and its moments are
/// counted anew for what comes after that.
async fn run(scenario: &'static Scenario, faults: &[Fault], unheard: usize, has_accents: bool, school: &Lessons) -> Run {
    let (world, bytes) = (World::new(), Arc::new(Mutex::new(Vec::new())));
    let mut left = faults;
    loop {
        let fate = Fate::new(left);
        let end = tokio::select! {
            biased;
            () = fate.death() => None,
            end = live_and_learn(scenario, &world, &bytes, &fate, unheard, has_accents, Claude::new(scenario, true, false, 0), school) => Some(end),
        };
        if let Some((text, has_worked, cards)) = end {
            return Run { text, has_worked, cards, moments: fate.moments(), world };
        }
        let last = left.iter().position(|fault| matches!(fault, Fault::Kill(_))).expect("it died of something");
        left = &left[last + 1..];
    }
}

/// What must never be, whatever went wrong.
fn flaws(scenario: &Scenario, end: &Run) -> Vec<&'static str> {
    let counts: Vec<usize> = scenario.facts.iter().map(|fact| end.world.count(fact)).collect();
    let is_named = ["Emin değilim", "Olmadı", "olmadı"].iter().any(|words| end.text.contains(words));
    let found = [
        (counts.iter().any(|count| *count > 1), "TWICE"),
        // whatever is said to be done is done
        (end.has_worked && counts.contains(&0), "NOT DONE"),
        (end.world.facts().len() != counts.iter().sum::<usize>(), "SOMETHING ELSE"),
        // what is not done or not certain is named
        (!end.has_worked && !is_named, "NOT SAID"),
    ];
    found.into_iter().filter(|(is_so, _)| *is_so).map(|(_, what)| what).collect()
}

/// Every moment of a job is hit by everything that can go wrong, and some of them by two things. Prints how it went.
async fn torment(scenario: &'static Scenario, school: &Lessons) {
    let calm = run(scenario, &[], 0, false, school).await;
    let asked = |cards: &[Inquiry]| cards.iter().filter(|card| card.question.starts_with("Bir daha")).count();
    assert!(calm.has_worked, "{}: {} {:?}", scenario.said, calm.text, calm.world.facts());
    assert_eq!((asked(&calm.cards), flaws(scenario, &calm)), (0, Vec::new()), "{}: {:?}", scenario.said, calm.world.facts());
    // whether a plain request worked only Claude says
    let is_plain = !scenario.plan[0].starts_with("part ");
    let may_be = |fault: &Fault| !(is_plain && matches!(fault, Fault::Ignore(_)));
    let single = calm.moments.iter().enumerate().flat_map(|(at, moment)| moment.faults(at)).filter(may_be);
    let mut faults: Vec<Vec<Fault>> = single.map(|fault| vec![fault]).collect();
    let mut dice = calm.moments.len();
    let mut roll = |sides: usize| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (dice >> 33) % sides
    };
    let pairs = std::env::var("PAIRS").ok().and_then(|pairs| pairs.parse().ok()).unwrap_or(4);
    for _ in 0..pairs {
        let first = faults[roll(faults.len())].clone();
        let second = [Fault::Kill, Fault::Cut, Fault::Lose, Fault::Silence, Fault::Interrupt, Fault::Kill][roll(6)](roll(calm.moments.len()));
        faults.push([first, vec![second]].concat());
    }
    let (mut whole, mut questions, mut wrong) = (0, 0, Vec::new());
    for (index, faults) in faults.iter().enumerate() {
        // alternate accented and plain wording across faults rather than doubling every single simulation
        let has_accents = index % 2 == 1;
        let end = run(scenario, faults, 0, has_accents, school).await;
        let is_patient = !matches!(faults[..], [Fault::Interrupt(_)]) || (end.has_worked && asked(&end.cards) == 0);
        // nothing broke if he only wanted something else first
        for flaw in flaws(scenario, &end).into_iter().chain((!is_patient).then_some("NOT PATIENT")) {
            wrong.push(format!("{flaw}, {faults:?}: {:?}, and it said: {}", end.world.facts(), end.text));
        }
        (whole, questions) = (whole + usize::from(end.has_worked), questions + asked(&end.cards));
    }
    let runs = faults.len();
    println!("{runs:>4} runs, {whole:>4} ended whole, the owner was asked {questions:>3} times whether to do something again: {}", scenario.said);
    assert!(wrong.is_empty(), "{} of {runs} went wrong in \"{}\":\n{}", wrong.len(), scenario.said, wrong.join("\n"));
}

/// The scenario, already cut into its parts.
fn job(scenario: &'static Scenario, id: &str, since: DateTime) -> Job {
    let lines: Vec<String> = scenario.plan.iter().map(|line| (*line).to_owned()).collect();
    let parts = freefall::core::job::read(&lines, &|app| catalog().find(app).is_some()).expect("a good plan");
    Job::new(id, scenario.said, false, parts, since)
}

#[tokio::test(start_paused = true)]
async fn a_question_nobody_answers_waits_until_everything_else_is_done() {
    let scenario = &SCENARIOS[6];
    let end = run(scenario, &[], 1, false, &Lessons::default()).await;
    assert!(end.has_worked, "{}", end.text);
    // Spotify came first, then Duolingo was asked about once more, and nothing was asked a third time
    assert_eq!(end.world.facts(), ["yüklendi: Spotify", "yüklendi: Duolingo"]);
    assert_eq!(end.cards.iter().map(|card| card.question.as_str()).collect::<Vec<_>>(), ["Yükleyeyim mi?"]);
}

#[test]
fn only_what_the_owner_still_wants_goes_on() {
    let now: DateTime = "2026-12-25T21:00:00".parse().expect("a time");
    let mut jobs = freefall::store::Passing::default();
    let mut runner = Runner::default();
    // nobody hears how it ended, so it waits; somebody who comes is told
    let over = job(&SCENARIOS[4], "over", now).begun(1).failed(1, "yok").begun(1).failed(1, "yok");
    jobs::save(&mut jobs, over).expect("memory works");
    assert!(!runner.has_work(&jobs, "", false, now) && runner.has_work(&jobs, "", true, now));
    jobs::remove(&mut jobs, "over").expect("memory works");
    // a plain request is only remembered, there is nothing to go on with
    jobs::save(&mut jobs, Job::new("plain", "Ali'ye yaz", false, Vec::new(), now)).expect("memory works");
    assert!(!runner.has_work(&jobs, "", true, now));
    jobs::save(&mut jobs, job(&SCENARIOS[0], "a", now)).expect("memory works");
    assert!(runner.has_work(&jobs, "", true, now));
    // the same words again are the same wish, but not the same as what was planned with them
    assert_eq!(runner.hear(&mut jobs, "yarın Oulu'da hava nasılsa ornek.fi'deki formdan Ali'ye ve Ayşe'ye yaz.", now).expect("memory works"), Some("Bunu zaten yapıyorum."));
    assert!(jobs::unfinished(&jobs, SCENARIOS[0].said).is_none());
    // nobody has asked him anything
    for other in ["Ali'ye yaz", "Evet", "Tamam", "Saat kaç"] {
        assert_eq!(runner.hear(&mut jobs, other, now).expect("memory works"), None, "{other}");
    }
    // he looks at something else for a moment
    runner.make_way(&mut jobs).expect("memory works");
    runner.step_aside(now);
    assert!(!runner.has_work(&jobs, "", true, now.saturating_add(9.seconds())) && runner.has_work(&jobs, "", true, now.saturating_add(10.seconds())));
    runner.wake();
    // he stops one of them and not the other
    jobs::save(&mut jobs, job(&SCENARIOS[1], "b", now)).expect("memory works");
    runner.stop(&mut jobs, "a").expect("memory works");
    assert_eq!(jobs.all().iter().map(|job| job.id.as_str()).collect::<Vec<_>>(), ["plain", "b"]);
    assert!(runner.has_work(&jobs, "", true, now));
    assert_eq!(runner.hear(&mut jobs, "Dur!", now).expect("memory works"), Some("Durdurdum."));
    assert!(!runner.has_work(&jobs, "", true, now));
    // without a job it means something else
    assert_eq!(runner.hear(&mut jobs, "Dur!", now).expect("memory works"), None);
}

/// What broke off is taken up in one place, which looks whether it may be: never beside the same request that is running, nor while he is asked something.
#[tokio::test(start_paused = true)]
async fn what_broke_off_is_not_taken_up_beside_its_double_or_an_open_question() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[7], World::new(), Fate::new(&[]), catalog());
    let mut team = Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    let (words, now) = ("Belediyenin sitesinde kaydımı aç", team.now());
    let broken = jobs::broken_off(&freefall::store::Passing::default(), "old", words, "", &Trail::default(), now.saturating_sub(20.minutes()));
    let is_left = |disk: &dyn Keep| jobs::find(disk, "old").is_some_and(|job| job.is_old(now));
    let mut runner = Runner::default();
    // nobody called for it, so it may have been said in the room
    jobs::save(&mut team.disk, broken.clone()).expect("the disk works");
    assert_eq!((runner.hear(&mut team.disk, words, now).expect("the disk works"), is_left(&team.disk)), (None, true));
    // he has asked for the same since, and that is on its way
    jobs::save(&mut team.disk, Job { id: "new".into(), words: words.into(), ..job(scenario, "new", now) }).expect("the disk works");
    assert_eq!((runner.take_up(&mut team.disk, words, |_| true, now).expect("the disk works"), is_left(&team.disk)), (None, true));
    assert_eq!((runner.hear(&mut team.disk, words, now).expect("the disk works"), is_left(&team.disk)), (Some("Bunu zaten yapıyorum."), true));
    // nor with other words, also when the old one was written down last
    jobs::remove(&mut team.disk, "old").expect("the disk works");
    jobs::save(&mut team.disk, broken.clone()).expect("the disk works");
    runner.take_up(&mut team.disk, "Devam et", |_| true, now).expect("the disk works");
    assert!(is_left(&team.disk), "the old one stays where it is");
    jobs::remove(&mut team.disk, "new").expect("the disk works");
    // he is called to sign in somewhere, and that call stays open
    freefall::ports::Device::open(&mut team.phone, "com.apple.mobilesafari", Some("https://www.ornek.fi/sepet")).await.expect("opened");
    let page = team.look().await.expect("a page");
    let gate = Gate::by_hand(Need::Login, "ornek.fi'ye giriş yap", "mobilesafari", "com.apple.mobilesafari", &page, now);
    jobs::save(&mut team.disk, job(scenario, "a1", now).begun(1).parked(1, gate)).expect("the disk works");
    runner.go_on(&mut team).await.expect("the disk works");
    assert_eq!(runner.take_up(&mut team.disk, words, |_| true, now).expect("the disk works"), None);
    assert!(runner.hear(&mut team.disk, words, now).expect("the disk works").is_some_and(|text| text.starts_with("Önce")));
    assert!(is_left(&team.disk) && runner.open_call(&team.disk).is_some_and(|(job, _)| job.id == "a1"));
}

/// On 2026-12-27 the line broke in the middle of a request, and what he said then went to somebody who knew nothing of it.
#[test]
fn what_broke_off_goes_on_by_itself_for_a_while_and_after_that_when_he_says_so() {
    let at = |time: &str| -> DateTime { format!("2026-12-27T{time}").parse().expect("a time") };
    let mut jobs = freefall::store::Passing::default();
    let mut runner = Runner::default();
    let words = "Belediyenin sitesinde kaydımı aç";
    let broken = jobs::broken_off(&freefall::store::Passing::default(), "a", words, "", &Trail::default(), at("22:20:45"));
    jobs::save(&mut jobs, broken.clone()).expect("memory works");
    // only while he can stop it
    assert!(runner.has_work(&jobs, "", true, at("22:20:46")) && !runner.has_work(&jobs, "", false, at("22:20:46")));
    assert!(!broken.is_old(at("22:23:00")) && broken.is_old(at("22:24:00")));
    // what he asks for since may be the same in other words, so nobody speaks of it any more
    runner.give_way(&mut jobs, at("22:21:00")).expect("memory works");
    assert!(jobs.all()[0].is_quiet() && !runner.has_work(&jobs, "", true, at("22:21:00")));
    for other in ["Şarkıya devam et", "bitti", "saat kaç"] {
        assert_eq!(runner.take_up(&mut jobs, other, |_| true, at("22:34:00")).expect("memory works"), None, "{other}");
    }
    for said in ["Devam et", "kaldığın yerden devam et", "belediyenin sitesinde kaydımı aç"] {
        runner.give_way(&mut jobs, at("22:33:00")).expect("memory works");
        assert_eq!(runner.take_up(&mut jobs, said, |_| true, at("22:34:00")).expect("memory works").as_deref(), Some(words), "{said}");
        assert!(!jobs.all()[0].is_old(at("23:30:00")) && runner.has_work(&jobs, "", true, at("22:34:01")), "{said}");
    }
    // the next day it is gone
    runner.give_way(&mut jobs, at("22:35:00").saturating_add(1.days())).expect("memory works");
    assert!(jobs.all().is_empty());
    // without anything unfinished he means something else
    assert_eq!(runner.take_up(&mut jobs, "Devam et", |_| true, at("22:35:00")).expect("memory works"), None);
}

#[tokio::test(start_paused = true)]
async fn yesterdays_job_asks_first_and_the_latest_request_goes_first() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[5], World::new(), Fate::new(&[]), catalog());
    let mut team = Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    let since = team.now();
    let mut runner = Runner::default();
    jobs::save(&mut team.disk, job(scenario, "old", since.saturating_sub(13.hours()))).expect("the disk works");
    runner.go_on(&mut team).await.expect("the disk works");
    let (_, card) = runner.open_call(&team.disk).expect("he is asked");
    assert_eq!((card.question.as_str(), card.content.as_str(), world.facts().len()), ("Devam edeyim mi?", scenario.said, 0));
    assert!(!runner.has_work(&team.disk, "", true, team.now()));
    // what he asks for now does not wait for an answer about yesterday
    jobs::save(&mut team.disk, job(scenario, "new", since)).expect("the disk works");
    runner.go_on(&mut team).await.expect("the disk works");
    assert_eq!(world.facts(), ["anımsatıcı: süt"]);
    jobs::remove(&mut team.disk, "new").expect("the disk works");
    runner.go_on(&mut team).await.expect("the disk works");
    let now = team.now();
    assert_eq!(runner.hear(&mut team.disk, "Hayır", now).expect("the disk works"), Some("Tamam."));
    assert!(team.disk.all().iter().all(|job| job.end.is_some()) && !runner.has_work(&team.disk, "", true, now));
}

/// Words on that card go along with the job, and words on another one change nothing.
#[tokio::test(start_paused = true)]
async fn chat_words_on_yesterdays_card_go_along_with_the_job() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[5], World::new(), Fate::new(&[]), catalog());
    let mut team = Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    let (now, mut runner) = (team.now(), Runner::default());
    jobs::save(&mut team.disk, job(scenario, "old", now.saturating_sub(13.hours()))).expect("the disk works");
    runner.go_on(&mut team).await.expect("the disk works");
    let (_, card) = runner.open_call(&team.disk).expect("he is asked");
    runner.answer_in_words(&mut team.disk, "Göndereyim mi?", "evet", None, now).expect("the disk works");
    assert!(runner.open_call(&team.disk).is_some_and(|(job, _)| job.words == scenario.said));
    runner.answer_in_words(&mut team.disk, &card.id(), "olur, kısa tut", None, now).expect("the disk works");
    assert!(runner.open_call(&team.disk).is_none());
    assert!(jobs::find(&team.disk, "old").is_some_and(|job| job.words.ends_with("kısa tut") && job.was_asked(scenario.said) && !job.is_old(now)));
}

#[tokio::test(start_paused = true)]
async fn a_button_that_was_pressed_when_the_line_broke_is_not_pressed_again() {
    // a Mac that stops there still knows nothing of such a button: a plain request writes only what says that it cannot be undone
    let scenario = &SCENARIOS[18];
    let moments = run(scenario, &[], 0, false, &Lessons::default()).await.moments.len();
    let single = (0..moments).flat_map(|at| [vec![Fault::Cut(at)], vec![Fault::Lose(at)], vec![Fault::Silence(at)]]);
    // and once more at any moment after that
    let twice = (0..moments).flat_map(|at| (at + 1..at + 14).flat_map(move |next| [vec![Fault::Cut(at), Fault::Cut(next)], vec![Fault::Cut(at), Fault::Lose(next)], vec![Fault::Lose(at), Fault::Cut(next)]]));
    let faults = single.chain(twice);
    let mut whole = 0;
    for faults in faults {
        let end = run(scenario, &faults, 0, false, &Lessons::default()).await;
        // he said no when he was asked to have it pressed once more, and that is what he hears
        let is_told = end.has_worked || ["Onayın olmadan", "Olmadı", "Emin değilim"].iter().any(|words| end.text.contains(words));
        assert!(end.world.facts().len() <= 1 && is_told && (!end.has_worked || end.world.facts().len() == 1), "{faults:?}: {:?}, and it said: {}", end.world.facts(), end.text);
        whole += usize::from(end.has_worked);
    }
    assert!(whole > moments, "{whole}");
}

/// A part names what the app will show before anybody has seen the page, and that may never stand there. Then he was asked six times in a row whether to do it again
/// (the exam of 2026-12-30). Once is enough: after that he hears that nobody is sure, and what whoever did it has seen.
#[tokio::test(start_paused = true)]
async fn whether_to_do_it_again_is_asked_once() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[14], World::new(), Fate::new(&[]), catalog());
    let mut team = Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    let now = team.now();
    let mut begun = job(scenario, "a1", now);
    begun.parts[0].there = vec!["Hiçbir sayfada yazmaz".into()];
    jobs::save(&mut team.disk, begun).expect("the disk works");
    let (mut runner, mut asked) = (Runner::default(), 0);
    for _ in 0..200 {
        let now = team.now();
        if team.end.is_some() {
            break;
        } else if runner.has_work(&team.disk, "", true, now) {
            runner.go_on(&mut team).await.expect("the disk works");
        } else if runner.open_call(&team.disk).is_some_and(|(_, card)| card.question.starts_with("Bir daha")) {
            asked += 1;
            runner.answer(&mut team.disk, true, now).expect("the disk works");
        } else {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    let (text, has_worked) = team.end.expect("it comes to an end");
    assert_eq!((asked, has_worked), (1, false), "{text}");
    assert!(text.contains("Emin değilim: Berberden yarın 10:00'a yer ayırt. Yerini ayırttım."), "{text}");
}

#[tokio::test(start_paused = true)]
async fn a_no_is_not_asked_about_again() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[6], World::new(), Fate::new(&[]), catalog());
    let mut team = Team { says_yes: false, ..Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0)) };
    let now = team.now();
    jobs::save(&mut team.disk, job(scenario, "a1", now)).expect("the disk works");
    let mut runner = Runner::default();
    while team.end.is_none() {
        runner.go_on(&mut team).await.expect("the disk works");
    }
    // once for each of the two apps
    assert_eq!((team.asked, world.facts().len(), team.end.is_some_and(|(_, has_worked)| has_worked)), (2, 0, false));
}

#[tokio::test(start_paused = true)]
async fn the_owner_has_time_from_when_he_is_called() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[7], World::new(), Fate::new(&[]), catalog());
    let mut team = Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    // the page was found many hours ago, and until now there was something else to do
    let found = team.now().saturating_sub(11.hours());
    freefall::ports::Device::open(&mut team.phone, "com.apple.mobilesafari", Some("https://www.ornek.fi/sepet")).await.expect("opened");
    let page = team.look().await.expect("a page");
    let gate = Gate::by_hand(Need::Login, "ornek.fi'ye giriş yap", "mobilesafari", "com.apple.mobilesafari", &page, found);
    let parked = job(scenario, "a1", found).begun(1).parked(1, gate);
    jobs::save(&mut team.disk, parked.clone()).expect("the disk works");
    let mut runner = Runner::default();
    runner.go_on(&mut team).await.expect("the disk works");
    assert!(runner.open_call(&team.disk).is_some());
    world.sign_in();
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        runner.watch(&mut team).await.expect("the disk works");
    }
    assert!(runner.open_call(&team.disk).is_none() && runner.has_work(&team.disk, "", true, team.now()));
    // nobody watches for hours, but he can still say so, and need not say it twice
    jobs::save(&mut team.disk, parked).expect("the disk works");
    let mut runner = Runner::default();
    runner.go_on(&mut team).await.expect("the disk works");
    tokio::time::sleep(Duration::from_secs(2 * 60 * 60)).await;
    runner.watch(&mut team).await.expect("the disk works");
    assert!(runner.open_call(&team.disk).is_some());
    let now = team.now();
    assert_eq!(runner.hear(&mut team.disk, "Yaptım", now).expect("the disk works"), Some("Tamam."));
    runner.go_on(&mut team).await.expect("the disk works");
    assert_eq!((world.facts(), runner.open_call(&team.disk)), (vec!["sipariş: Kulaklık".to_owned()], None));
}

/// iOS signs in by itself with what it keeps, once he has looked at the phone. If he does not, he does it by hand.
#[tokio::test(start_paused = true)]
async fn ios_signs_in_when_he_looks_at_the_phone() {
    for is_there in [true, false] {
        let (scenario, world, fate) = (&SCENARIOS[7], World::new(), Fate::new(&[]));
        world.keep_password();
        if !is_there {
            world.put_out_of_sight();
        }
        let (text, has_worked, cards) = live_and_learn(scenario, &world, &Arc::default(), &fate, 0, false, Claude::new(scenario, true, false, 0), &Lessons::default()).await;
        assert!(has_worked, "{text}");
        let (signed_in, by_hand) = (world.count("giriş: ali"), cards.iter().filter(|card| card.question.contains("Giriş")).count());
        assert_eq!((signed_in, by_hand, world.count("sipariş")), if is_there { (1, 0, 1) } else { (0, 1, 1) }, "{:?} {cards:?}", world.facts());
    }
}

#[test]
fn a_job_on_the_disk_is_the_same_job() {
    let folder = std::env::temp_dir().join(format!("freefall-tests-{}", std::process::id()));
    let now: DateTime = "2026-12-25T21:00:00".parse().expect("a time");
    let kept = job(&SCENARIOS[1], "a", now).begun(1).kept(1, "yer", &["Kauppakatu 12".into()]);
    jobs::save(&mut freefall::store::Jobs::load_from(&folder, &Seal::new(&[7; 32])).expect("an empty folder"), kept.clone()).expect("written");
    assert_eq!(freefall::store::Jobs::load_from(&folder, &Seal::new(&[7; 32])).expect("readable").all(), [kept]);
    let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(folder.join("jobs.sealed")).expect("a file").permissions());
    assert_eq!(mode & 0o777, 0o600);
    std::fs::remove_dir_all(folder).expect("cleaned up");
}

/// The same jobs with the real Claude, who has never seen this phone. Run one with:
/// JOB=2,7 cargo test --test jobs -- --ignored --nocapture
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn the_real_claude_does_them_too() {
    let chosen: Vec<usize> = std::env::var("JOB").unwrap_or_default().split(',').filter_map(|job| job.parse().ok()).collect();
    let mut wrong = Vec::new();
    for (index, scenario) in SCENARIOS.iter().enumerate().filter(|(index, _)| chosen.is_empty() || chosen.contains(index)) {
        println!("\n{index}. {}", scenario.said);
        let (world, bytes, fate, start) = (World::new(), Arc::new(Mutex::new(Vec::new())), Fate::new(&[]), Instant::now());
        let (text, has_worked, cards) = live_and_learn(scenario, &world, &bytes, &fate, 0, false, Claude::new(scenario, true, true, 0), &Lessons::default()).await;
        let facts = world.facts();
        println!("    {:.0} s, {}: {text}\n    {facts:?}\n    asked: {:?}", start.elapsed().as_secs_f64(), if has_worked { "whole" } else { "NOT WHOLE" }, cards.iter().map(|card| &card.question).collect::<Vec<_>>());
        // the words are Claude's own, so only how much happened can be compared. Nobody stands twice in the list that it reads itself
        let expected = if index == 15 { 3 } else { scenario.facts.len() };
        // whatever rings in these has to do with something tomorrow
        let tomorrow = jiff::Zoned::now().date().tomorrow().expect("a day");
        let is_on_its_day = !scenario.said.starts_with("Yarınki toplantımdan") || world.rings().iter().all(|at| at.date() == tomorrow);
        if !has_worked || !is_on_its_day || facts.len() != expected {
            wrong.push(format!("{}: {facts:?}", scenario.said));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

macro_rules! jobs {
    ($($name:ident $index:literal)*) => {$(
        #[tokio::test(start_paused = true)]
        async fn $name() {
            torment(&SCENARIOS[$index], &Lessons::default()).await;
        }
    )*};
}

jobs! {
    the_weather_goes_to_two_people 0
    a_meeting_becomes_a_way_and_a_message 1
    an_appointment_is_cancelled_and_told 2
    two_alarms_are_deleted 3
    a_note_becomes_reminders 4
    reminders_are_written_by_hand 5
    two_apps_are_installed 6
    an_order_waits_for_the_sign_in 7
    two_settings_become_a_note 8
    a_meeting_sets_an_alarm 9
    three_final_steps_in_three_apps 10
    everybody_invited_is_told 11
    a_plain_request_waits_for_the_sign_in_and_sends_once 12
    three_chats_get_the_same_message 13
    a_button_that_does_not_say_what_it_does 14
    somebody_stands_twice_in_a_list 15
    a_long_note_is_written_once 16
    two_notes_are_found_and_deleted 17
    what_stood_on_the_page_before_is_handed_on 19
}

/// A part that a habit does is guarded like any other.
#[tokio::test(start_paused = true)]
async fn what_is_known_happens_only_once_as_well() {
    let known: [(usize, &str, &[&str]); 3] = [
        (3, "Saat'te * alarmını sil", &["open \"Saat\"", "tap \"*1\"", "tap \"Alarmı Sil\"", "done \"*1 alarmını sildim.\""]),
        (6, "* uygulamasını yükle", &["find \"App Store\" \"*1\"", "tap \"*1\"", "tap \"Al\"", "expect \"Aç\"", "done \"*1 yüklendi.\""]),
        (13, "WhatsApp'ta * kişisine toplantı iptal yaz", &["open \"WhatsApp\"", "tap \"*1\"", "type \"Mesaj\" \"Toplantı iptal\"", "tap \"Gönder\"", "expect \"Toplantı iptal\"", "done \"*1 kişisine yazdım.\""]),
    ];
    for (index, pattern, lines) in known {
        let habits = habit::learned(&[], pattern, lines.iter().map(|line| (*line).to_owned()).collect(), DateTime::default());
        let school = Arc::new(Mutex::new(School { habits, ..School::default() }));
        run(&SCENARIOS[index], &[], 0, false, &school).await;
        assert_eq!(school.lock().unwrap_or_else(PoisonError::into_inner).known, SCENARIOS[index].facts.len(), "{pattern}");
        torment(&SCENARIOS[index], &school).await;
    }
}

/// The same jobs twice with the real Claude, the second time with what the teacher made of the first. Choose them with:
/// JOB=2,6 cargo test --features live-eval --test jobs twice -- --ignored --nocapture
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn the_parts_of_a_job_are_known_when_it_is_done_twice() {
    let chosen = std::env::var("JOB").unwrap_or_else(|_| "0,1,6,8".to_owned());
    let mut wrong = Vec::new();
    for index in chosen.split(',').filter_map(|job| job.parse::<usize>().ok()) {
        let scenario = &SCENARIOS[index];
        println!("\n{index}. {}", scenario.said);
        let (mut habits, mut rounds) = (Vec::new(), Vec::new());
        for _ in 0..2 {
            let school = Arc::new(Mutex::new(School { habits, ..School::default() }));
            let (world, bytes, fate, start) = (World::new(), Arc::new(Mutex::new(Vec::new())), Fate::new(&[]), Instant::now());
            let (text, has_worked, _) = live_and_learn(scenario, &world, &bytes, &fate, 0, false, Claude::new(scenario, true, true, 0), &school).await;
            let seconds = start.elapsed().as_secs_f64();
            let School { habits: learned, proven, thoughts, known, .. } = std::mem::take(&mut *school.lock().unwrap_or_else(PoisonError::into_inner));
            habits = learned;
            println!("  = {seconds:.1} s, {thoughts} thoughts, {known} parts known: {text}");
            rounds.push((seconds, thoughts));
            let expected = if index == 15 { 3 } else { scenario.facts.len() };
            // an app that he closes on the way does no harm
            if !has_worked || world.facts().iter().filter(|fact| !fact.starts_with("kapatıldı")).count() != expected {
                wrong.push(format!("{}: {:?}", scenario.said, world.facts()));
            }
            for (said, report) in proven.iter().filter(|(_, report)| report.thoughts > 0) {
                let (Outcome::Done(result) | Outcome::Answer(result)) = &report.outcome else { continue };
                let learned = match lesson::stretch(&report.way, report.gap) {
                    Ok(way) => learn(&Thinker::plan(MODEL), &Finished { said, way: &way.lines, result, page: &report.page, names: &[], facts: &[] }).await.expect("the teacher answers"),
                    Err(why) => Err(why),
                };
                println!("  ~ {said}: {learned:?}");
                if let Ok((pattern, lines)) = learned {
                    let others = rephrase(&Thinker::plan(MODEL), &pattern, &lines).await.expect("the teacher answers");
                    habits = habit::rephrased(&habit::learned(&habits, &pattern, lines, DateTime::default()), &pattern, &others);
                }
            }
        }
        println!("  > {:.1} s and {} thoughts, then {:.1} s and {}", rounds[0].0, rounds[0].1, rounds[1].0, rounds[1].1);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// Known ways, line by line

/// Carries out these lines without anybody who thinks. Returns how long each of them took, up to the first that did not work, and
/// why it did not.
async fn walk(world: &World, lines: &[&str]) -> (Vec<Duration>, Option<String>) {
    let (fate, catalog, scenario) = (Fate::new(&[]), catalog(), &SCENARIOS[0]);
    let mut phone = world.phone(&fate);
    let mut team = Team::new(scenario, world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    let steps = Mutex::new((Vec::new(), None));
    let tell = |event: Event| {
        let mut steps = steps.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Event::Step { ms, problem, .. }, None) = (event, &steps.1) {
            steps.0.push(Duration::from_secs_f64(ms / 1000.0));
            steps.1 = problem;
        }
    };
    let (_stop, stopped) = watch::channel(false);
    let known = lines.iter().map(|line| (*line).to_owned()).chain(["done \"Oldu.\"".to_owned()]).collect();
    let consent = Consent { mode: Mode::Smart, judge: Some(&mut team.judge), owner: None };
    let book = Book::new(&mut team.disk, "a1", scenario.said, None);
    let task = Task { numbers: &mut Numbers::default(), request: scenario.said, words: scenario.said, plans: &mut team.plans, layouts: &mut team.layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known, limits: Limits { may_change: true, apps: None }, consent, book, hands: None, web: None, vault: &[], stopped };
    let mut nobody = Claude::new(scenario, false, false, 0);
    let end = Agent::run(&mut phone, &mut nobody, &catalog, task, Start::Blank, &tell).await;
    let (steps, problem) = steps.into_inner().unwrap_or_else(PoisonError::into_inner);
    (steps, problem.or(end.err().map(|error| error.to_string())))
}

#[tokio::test(start_paused = true)]
async fn an_app_that_shows_nothing_yet_is_waited_for_but_not_for_ever() {
    let way = ["open \"mobiletimer\"", "tap \"06:41\"", "expect \"Alarmı Düzenle\""];
    for answer in [12, 400] {
        let paced = |blank: u64| World::paced(Pace { answer: Duration::from_millis(answer), blank: Duration::from_millis(blank) });
        for blank in [0, 2_000] {
            let (steps, problem) = walk(&paced(blank), &way).await;
            println!("{answer} ms an answer, blank for {blank} ms: {:?} {problem:?}", steps.get(1));
            assert_eq!((steps.len(), problem), (4, None), "{answer} ms, {blank} ms");
        }
        let (steps, problem) = walk(&paced(60_000), &way).await;
        println!("{answer} ms an answer, blank for ever: {:?} {problem:?}", steps.get(1));
        assert!(problem.is_some_and(|why| why.contains("06:41")) && steps[1] < Duration::from_secs(8), "{answer} ms: {steps:?}");
    }
}

/// An answer belongs to the card he saw, not to another one that asks the same question.
#[tokio::test(start_paused = true)]
async fn a_yes_belongs_only_to_the_card_he_saw() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[1], World::new(), Fate::new(&[]), catalog());
    let mut team = Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    let now = team.now();
    let card = |content: &str| Inquiry { question: "Göndereyim mi?".into(), place: "Ali, WhatsApp".into(), content: content.into(), yes: "Gönder".into(), vault: None };
    let (first, second) = (card("15:00"), card("Yarın görüşürüz"));
    let parked = job(scenario, "a1", now)
        .begun(1)
        .parked(1, Gate::answer(first.clone(), now))
        .begun(2)
        .parked(2, Gate::answer(second.clone(), now));
    jobs::save(&mut team.disk, parked).expect("the disk works");
    let mut runner = Runner::default();

    // the first card is open: the answer for the second does nothing, the right one counts
    runner.go_on(&mut team).await.expect("the disk works");
    assert_eq!(runner.open_call(&team.disk).map(|(_, card)| card), Some(first.clone()));
    assert!(!runner.belongs_to_open(&team.disk, &second.id()));
    assert!(runner.belongs_to_open(&team.disk, &first.id()));

    // the second card is open now: the answer on its way for the first does nothing
    runner.answer(&mut team.disk, false, now).expect("the disk works");
    runner.go_on(&mut team).await.expect("the disk works");
    assert_eq!(runner.open_call(&team.disk).map(|(_, card)| card), Some(second.clone()));
    assert!(!runner.belongs_to_open(&team.disk, &first.id()));
    assert!(runner.belongs_to_open(&team.disk, &second.id()));
}

/// A card of his own hand says in its content who goes on when he is done, and that may just have changed.
#[tokio::test(start_paused = true)]
async fn a_card_by_hand_is_answered_when_its_content_has_changed() {
    let (scenario, world, fate, catalog) = (&SCENARIOS[1], World::new(), Fate::new(&[]), catalog());
    let mut team = Team::new(scenario, &world, &Arc::default(), &fate, &catalog, Claude::new(scenario, true, false, 0));
    let now = team.now();
    let gate = Gate {
        need: Need::Hand,
        card: Inquiry { question: "Bunu senin yapman gerekiyor".into(), place: "Safari".into(), content: "Ali'ye yaz. Bitince devam ederim.".into(), yes: "Devam".into(), vault: None },
        apps: vec!["com.apple.mobilesafari".into()],
        page: Vec::new(),
        since: now,
        was_led: false,
        was_called: false,
    };
    jobs::save(&mut team.disk, Job::of_one("a1", "Ali'ye yaz", false, gate, &[], now)).expect("the disk works");
    let mut runner = Runner::default();
    runner.go_on(&mut team).await.expect("the disk works");
    let seen = runner.open_call(&team.disk).map(|(_, card)| card).expect("he is asked");
    // what is under the card changes once nobody watches him any more
    let job = jobs::find(&team.disk, "a1").cloned().expect("the job").on_his_word(1);
    jobs::save(&mut team.disk, job).expect("the disk works");
    let changed = runner.open_call(&team.disk).map(|(_, card)| card).expect("still open");
    assert_ne!(seen.id(), changed.id());
    assert!(runner.belongs_to_open(&team.disk, &seen.id()));
}
