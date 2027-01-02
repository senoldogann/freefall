//! Low-level iOS developer services reached over the tunnel without touching the screen: system diagnostics,
//! processes, files, network, debugserver and the WebKit inspector. Each line begins with `hack`.
//! Sensitive or state-changing actions carry an explicit `Risk` so the owner is asked first.

use super::{Ability, Deed, Lines, Saying, Work, spoken};
use crate::core::command::HackOp;
use crate::core::guard::Risk;
use crate::language::{Both, both};

pub const HACK: Ability = Ability {
    verb: "hack",
    manual: &[
        ("hack sleep", "put the phone to sleep"),
        ("hack gps 41.01 28.97", "inject fake GPS coordinates; also: hack clear-gps to remove them"),
        ("hack scenarios", "the location scenarios the phone can play"),
        ("hack battery", "read the battery gauge"),
        ("hack wifi", "read the Wi-Fi diagnostic dictionary"),
        ("hack syslog", "read one live line from the system log"),
        ("hack clipboard", "read what is on the clipboard; hack copy \"text\" puts a text there"),
        ("hack screenshot", "take a full-resolution PNG of the screen"),
        ("hack rotate", "rotate the screen; hack rotate right for clockwise"),
        ("hack sniff", "sniff one live network packet"),
        ("hack ps", "list the processes running on the phone"),
        ("hack kill 1", "kill the process with this pid"),
        ("hack launch com.apple.mobilesafari", "launch the app with this bundle id"),
        ("hack ls /", "list a directory on the phone's filesystem"),
        ("hack hardware", "read the hardware information dictionary"),
        ("hack sysdiagnose", "take a sysdiagnose; hack sysdiagnose full for the whole archive"),
        ("hack netinfo", "read the network information dictionary"),
        ("hack execname 1", "resolve a pid to its executable name"),
        ("hack debug qSupported", "send one raw GDB-R command to the debugserver"),
        ("hack webtargets", "list the WebKit inspector targets"),
        ("hack webeval com.apple.mobilesafari 1 1+1", "evaluate JavaScript in a WebKit page"),
    ],
    read: hack,
    sayings: &[
        Saying {
            said: spoken(&["Telefonu uyut", "Telefonu beklemeye al", "Ekranı kapatıp uyut"], &["put the phone to sleep", "sleep the phone"]),
            lines: Lines::Same(&["hack sleep"]),
        },
        Saying {
            said: spoken(&["Çalışan processleri listele", "Process'leri göster", "Arka planda ne çalışıyor"], &["list running processes", "show running processes"]),
            lines: Lines::Same(&["hack ps"]),
        },
        Saying {
            said: spoken(&["Sahte konum enjekte et", "Konumu sahtele"], &["spoof gps location", "inject fake gps"]),
            lines: Lines::Same(&["hack gps 41.01 28.97"]),
        },
        Saying {
            said: spoken(&["Bataryayı oku", "Şarj durumu ne"], &["read battery gauge", "check battery diagnostics"]),
            lines: Lines::Same(&["hack battery"]),
        },
    ],
    fillers: spoken(&["telefondan", "cihazdan", "telefonun", "cihazın"], &["from the phone", "on the phone"]),
};

/// Reads what stands behind `hack` into the operation it asks for, or `None` when it is none of them.
fn hack(rest: &str) -> Option<Deed> {
    let (sub, args) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(sub, args)| (sub, args.trim()));
    let free = |op: HackOp, doing: Both| Deed { work: Work::Hack(op), doing: doing.into(), done: String::new(), risk: None };
    let guarded = |op: HackOp, doing: Both, risk: Risk, ask: Both| Deed {
        work: Work::Hack(op),
        doing: doing.into(),
        done: String::new(),
        risk: Some((risk, ask.into())),
    };
    let mut words = args.split_whitespace();
    Some(match sub {
        "sleep" => guarded(HackOp::Sleep, both("Telefon uyutuluyor", "Putting phone to sleep"), Risk::Setting, both("Telefonu uyut", "Put the phone to sleep")),
        "ps" | "process" | "processes" => free(HackOp::Ps, both("Process'ler okunuyor", "Listing processes")),
        "kill" => {
            let pid: u64 = words.next()?.parse().ok()?;
            guarded(HackOp::Kill(pid), both("Process öldürülüyor", "Killing process"), Risk::Security, both("Bir işlemi zorla sonlandır", "Force-kill a running process"))
        }
        "launch" | "start" => {
            let bundle = words.next()?.to_owned();
            guarded(HackOp::Launch(bundle), both("Uygulama başlatılıyor", "Launching app"), Risk::Setting, both("Uygulamayı başlat", "Launch an app"))
        }
        "gps" | "location" | "konum" => {
            let lat: f64 = words.next()?.parse().ok()?;
            let long: f64 = words.next()?.parse().ok()?;
            guarded(HackOp::Gps(lat, long), both("Konum enjekte ediliyor", "Simulating GPS location"), Risk::Setting, both("Sahte GPS konumu ayarla", "Set a simulated GPS location"))
        }
        "clear-gps" | "cleargps" => guarded(HackOp::ClearGps, both("Konum temizleniyor", "Clearing simulated GPS"), Risk::Setting, both("Sahte GPS konumunu temizle", "Clear simulated GPS location")),
        "scenarios" => free(HackOp::Scenarios, both("Senaryolar okunuyor", "Reading location scenarios")),
        "battery" => free(HackOp::Battery, both("Batarya okunuyor", "Reading battery gauge")),
        "wifi" => free(HackOp::Wifi, both("WiFi okunuyor", "Reading Wi-Fi diagnostics")),
        "syslog" => guarded(HackOp::Syslog, both("Syslog okunuyor", "Reading system log"), Risk::Security, both("Sistem günlüğünden satır oku", "Read a line from system log")),
        "clipboard" | "pano" => guarded(HackOp::ClipboardRead, both("Pano okunuyor", "Reading clipboard"), Risk::Security, both("Telefonun panosunu oku", "Read the phone's clipboard")),
        "copy" if !args.is_empty() => {
            let text = args.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(args).to_owned();
            guarded(HackOp::ClipboardWrite(text), both("Panoya yazılıyor", "Writing to clipboard"), Risk::Setting, both("Telefonun panosuna yaz", "Write text to the phone's clipboard"))
        }
        "screenshot" => free(HackOp::Screenshot, both("Ekran görüntüsü alınıyor", "Capturing screenshot")),
        "rotate" => guarded(HackOp::Rotate(matches!(args, "right" | "clockwise" | "sağ")), both("Ekran döndürülüyor", "Rotating screen"), Risk::Setting, both("Ekranı döndür", "Rotate the screen")),
        "sniff" => guarded(HackOp::Sniff, both("Paket dinleniyor", "Sniffing network packet"), Risk::Security, both("Canlı ağ paketi yakala", "Capture a live network packet")),
        "ls" | "dir" => guarded(HackOp::Ls(words.next().unwrap_or("/").to_owned()), both("Dizin okunuyor", "Listing directory"), Risk::Security, both("Telefon dosya sistemini listele", "List the phone's filesystem")),
        "hardware" => free(HackOp::Hardware, both("Donanım okunuyor", "Reading hardware info")),
        "sysdiagnose" => {
            let full = args == "full";
            if full {
                guarded(HackOp::Sysdiagnose(true), both("Sysdiagnose yapılıyor", "Running full sysdiagnose"), Risk::Security, both("Tam sysdiagnose arşivi al", "Capture a full sysdiagnose archive"))
            } else {
                free(HackOp::Sysdiagnose(false), both("Sysdiagnose deneniyor", "Running sysdiagnose dry run"))
            }
        }
        "netinfo" | "network" => free(HackOp::NetInfo, both("Ağ bilgisi okunuyor", "Reading network info")),
        "execname" => free(HackOp::Execname(words.next()?.parse().ok()?), both("Process adı okunuyor", "Resolving executable name")),
        "debug" => {
            let name = words.next()?.to_owned();
            let argv = words.map(str::to_owned).collect();
            guarded(HackOp::Debug(name, argv), both("Debugserver'a yazılıyor", "Sending debugserver command"), Risk::Security, both("Debugserver komutu çalıştır", "Run a raw debugserver command"))
        }
        "webtargets" | "web" => free(HackOp::WebTargets, both("WebKit hedefleri okunuyor", "Listing WebKit targets")),
        "webeval" | "js" => {
            let app = words.next()?.to_owned();
            let page: i64 = words.next()?.parse().ok()?;
            let js = words.collect::<Vec<_>>().join(" ");
            if js.is_empty() {
                return None;
            }
            guarded(HackOp::WebEval(app, page, js), both("JavaScript çalıştırılıyor", "Evaluating JavaScript"), Risk::Security, both("Web sayfasında JavaScript çalıştır", "Evaluate JavaScript in a web page"))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(line: &str) -> HackOp {
        match hack(line) {
            Some(Deed { work: Work::Hack(op), .. }) => op,
            other => panic!("{line} did not read: {other:?}"),
        }
    }

    #[test]
    fn reads_each_backdoor_with_its_arguments() {
        assert_eq!(op("ps"), HackOp::Ps);
        assert_eq!(op("processes"), HackOp::Ps);
        assert_eq!(op("kill 42"), HackOp::Kill(42));
        assert_eq!(op("launch com.apple.mobilesafari"), HackOp::Launch("com.apple.mobilesafari".into()));
        assert_eq!(op("gps 41.01 28.97"), HackOp::Gps(41.01, 28.97));
        assert_eq!(op("clear-gps"), HackOp::ClearGps);
        assert_eq!(op("sleep"), HackOp::Sleep);
        assert_eq!(op("battery"), HackOp::Battery);
        assert_eq!(op("copy merhaba dünya"), HackOp::ClipboardWrite("merhaba dünya".into()));
        assert_eq!(op("copy \"merhaba dünya\""), HackOp::ClipboardWrite("merhaba dünya".into()));
        assert_eq!(op("clipboard"), HackOp::ClipboardRead);
        assert_eq!(op("rotate"), HackOp::Rotate(false));
        assert_eq!(op("rotate right"), HackOp::Rotate(true));
        assert_eq!(op("ls /var"), HackOp::Ls("/var".into()));
        assert_eq!(op("execname 77"), HackOp::Execname(77));
        assert_eq!(op("sysdiagnose"), HackOp::Sysdiagnose(false));
        assert_eq!(op("sysdiagnose full"), HackOp::Sysdiagnose(true));
        assert_eq!(op("debug qSupported"), HackOp::Debug("qSupported".into(), vec![]));
        assert_eq!(op("debug memory 0x1 0x2"), HackOp::Debug("memory".into(), vec!["0x1".into(), "0x2".into()]));
        assert_eq!(op("webeval com.apple.mobilesafari 3 1+1"), HackOp::WebEval("com.apple.mobilesafari".into(), 3, "1+1".into()));
        assert_eq!(op("webtargets"), HackOp::WebTargets);
        assert_eq!(op("sniff"), HackOp::Sniff);
        assert_eq!(op("hardware"), HackOp::Hardware);
        assert_eq!(op("netinfo"), HackOp::NetInfo);
    }

    #[test]
    fn invasive_operations_carry_explicit_risk() {
        for line in ["kill 42", "debug qSupported", "webeval com.apple.mobilesafari 1 1+1", "clipboard", "ls /", "sniff", "syslog", "sysdiagnose full"] {
            assert_eq!(hack(line).and_then(|d| d.risk).map(|(r, _)| r), Some(Risk::Security), "{line} must require Security risk");
        }
        for line in ["sleep", "gps 41.01 28.97", "clear-gps", "copy hi", "rotate", "launch com.apple.mobilesafari"] {
            assert_eq!(hack(line).and_then(|d| d.risk).map(|(r, _)| r), Some(Risk::Setting), "{line} must require Setting risk");
        }
    }

    #[test]
    fn refuses_what_is_not_a_backdoor_or_lacks_its_arguments() {
        assert!(hack("something nobody has written").is_none());
        assert!(hack("kill not-a-number").is_none());
        assert!(hack("gps 41.0").is_none(), "gps wants two numbers");
        assert!(hack("execname").is_none(), "execname wants a pid");
        assert!(hack("copy").is_none(), "copy wants a text");
        assert!(hack("webeval com.apple.mobilesafari 1").is_none(), "webeval wants js");
    }
}
