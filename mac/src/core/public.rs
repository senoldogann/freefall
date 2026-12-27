//! Whether a sentence is surely a question for the internet, decided from the sentence alone, without a model.
//! A search may then begin beside the main thought, while the owner still speaks. The rule errs one way only:
//! a sentence it does not call surely is searched as today, after the thought; a sentence it calls surely wrongly
//! costs one search, and carries his own words to it, so the gates are strict and the lists short and general.
//! A name in it does not close the gate: a question for the web nearly always has one. Who keeps a private
//! name from the search is the searcher itself, told to answer "-" and search nothing then; that answer is
//! never told and counts as not taken.

use jiff::ToSpan;
use jiff::civil::Date;

use super::words::fold;

/// Kinds of things that are public, as stems. A kind has to be there still: "yarın" alone says nothing about whose it is.
const KINDS: &[&str] = &[
    "mac", "lig", "sampiyon", "kupa", "gol", "rekor", "hakem", "final", "olimpiyat", "baskan", "nufus", "baskent", "fiyat", "deprem", "secim", "film", "dizi", "kitap", "roman", "sarki", "yonetmen", "odul",
    "kur", "altin", "borsa", "faiz", "enflasyon", "grev", "bilet", "urun", "haber", "sezon", "tatil", "bitcoin", "takim", "nobel", "hisse", "maas", "oyuncu", "sarkici", "sefer", "sinav", "ulke",
    "sehir", "basbakan", "bakan", "kanun", "vergi", "asgari", "ezan", "ramazan", "bayram", "muze", "ucus", "hava",
];

/// Words that point at the talk before, at the screen, or at what is here. The searcher knows none of it.
const POINTING: &[&str] = &[
    "o", "bu", "su", "burasi", "burada", "orasi", "orada", "ekrandaki", "ekranda", "bunu", "sunu", "onu", "buna", "suna", "ona", "ondan", "bundan", "sundan", "onda", "bunda", "sunda", "buraya",
    "oraya", "suraya", "buradan", "oradan", "burayi", "orayi", "onlarin", "onlar", "bunlar", "sunlar", "bunlari", "onlari", "bunlara", "onlara", "bunun", "sunun", "bende", "sende",
];

/// His own things, by stem, in any person: "randevusu" and "mesajları" are his as surely as "randevum".
/// A public thing in the third person ("nüfusu", "fiyatı") is not here and stays open.
const PERSONAL: &[&str] = &["randevu", "toplanti", "mesaj", "sifre", "alarm", "takvim", "fatura"];

/// His own people, as he names them, and words for what is his or yours.
const HIS: &[&str] = &[
    "benim", "senin", "onun", "bizim", "sizin", "annem", "babam", "kardesim", "karim", "kocam", "oglum", "kizim", "abim", "ablam", "dedem", "ninem", "esim", "arkadasim", "komusum", "komsum",
];

/// Corrections and pointing back at what was said.
const BACK: &[&str] = &["yok", "hayir", "degil", "obur", "pardon", "digeri", "dedigim", "demistim", "onceki"];

/// Orders, as whole words. One anywhere closes the gate: a question with an order after it is two wishes.
/// "bakar mısın" is a polite order, so the question particle alone never opens the first gate either.
const ORDERS: &[&str] = &[
    "ac", "acar", "kapat", "gonder", "gonderir", "ara", "arar", "yaz", "oku", "okur", "cal", "calar", "baslat", "durdur", "ekle", "ekler", "sil", "hatirlat", "kurar", "uyandir", "etme", "yap",
    "getir", "soyle", "anlat", "goster", "bul", "hatirla", "bakar", "bak",
];

const QUESTION_WORDS: &[&str] = &["kim", "kac", "hangi", "nere", "nasil", "neden", "nicin", "ne"];
const PARTICLES: &[&str] = &["mi", "mu", "misin", "misiniz", "miyim", "miyiz", "miydi", "muydu", "midir", "mudur"];

fn words(sentence: &str) -> Vec<String> {
    fold(sentence).split_whitespace().map(str::to_owned).collect()
}

fn has_stem(words: &[String], stems: &[&str]) -> bool {
    words.iter().any(|word| stems.iter().any(|stem| word.starts_with(stem)))
}

fn has_word(words: &[String], wanted: &[&str]) -> bool {
    words.iter().any(|word| wanted.contains(&word.as_str()))
}

/// Endings a kind of thing may carry and still be that kind. A bare stem is not enough:
/// "kur" is in "kurulu" and "kurye", "gol" in "gölge", and none of those is public news.
const SUFFIXES: &[&str] = &[
    "", "i", "u", "si", "su", "in", "un", "nin", "nun", "a", "e", "da", "de", "ta", "te", "dan", "den", "tan", "ten", "lar", "ler", "lari", "leri", "larini", "lerini", "larda", "lerde",
    "lardan", "lerden", "lik", "luk", "ci", "cu", "sini", "sunu", "ina", "ine", "unda", "unde", "inda", "inde", "indan", "inden", "undan", "unden", "ini", "unu", "im", "um", "imiz", "umuz",
    "iniz", "unuz",
];

fn is_bounded(word: &str, stems: &[&str]) -> bool {
    stems.iter().any(|stem| word.strip_prefix(*stem).is_some_and(|rest| SUFFIXES.contains(&rest)))
}

fn is_kind(word: &str) -> bool {
    is_bounded(word, KINDS)
}

/// Whether the search may begin beside the thought. `names` are the names the Mac has learned.
pub fn surely(sentence: &str, names: &[String]) -> bool {
    let words = words(sentence);
    // his own: pointing, his people, what is his, a correction, a learned name
    let is_his = words.iter().any(|word| word.len() >= 5 && (word.ends_with("im") || word.ends_with("um")) && !is_kind(word));
    if has_word(&words, POINTING) || has_word(&words, BACK) || has_stem(&words, HIS) || has_stem(&words, PERSONAL) || is_his {
        return false;
    }
    if names.iter().any(|name| {
        let name = fold(name);
        name.split_whitespace().any(|part| part.len() >= 3 && words.iter().any(|word| word.starts_with(part)))
    }) {
        return false;
    }
    // a question, and no order anywhere in it
    let is_question = has_stem(&words, QUESTION_WORDS) || has_word(&words, PARTICLES);
    // an order may also end in "-sene/-sana": "eklesene", "açsana", "baksana"
    let is_order = has_word(&words, ORDERS) || words.iter().any(|word| word.len() > 5 && (word.ends_with("sene") || word.ends_with("sana")));
    if !is_question || is_order {
        return false;
    }
    // about a public kind of thing; "bugün" or "son" alone says nothing about whose it is
    words.iter().any(|word| is_kind(word))
}

const MONTHS: [&str; 12] = ["ocak", "subat", "mart", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim", "aralik"];
const WEEKDAYS: [&str; 7] = ["pazartesi", "sali", "carsamba", "persembe", "cuma", "cumartesi", "pazar"];

fn weekday(day: Date) -> &'static str {
    WEEKDAYS[usize::from(day.weekday().to_monday_one_offset().unsigned_abs()) - 1]
}

/// Whether the answer that was searched ahead may be taken for the `web "..."` line the thought wrote.
/// Words in small letters do not count: the thought nearly always writes the query in its own words.
/// What counts is a capitalised word or a number he did not say, so nothing it added out of the talk
/// (a place, somebody, a year) is lost. Free, because the searcher is told the date anyway: today's own
/// date and the day he named ("yarın", "cuma günü"), in numbers, month and weekday, and what stands in brackets
/// behind a name he said, as a share's letters stand behind it.
pub fn taken(line: &str, sentence: &str, today: Date) -> bool {
    let his = words(sentence);
    let said = |word: &str| {
        let stem: String = word.chars().take(4).collect();
        his.iter().any(|his| his.starts_with(&stem) || (his.chars().count() >= 3 && stem.starts_with(his.as_str())))
    };
    // the days whose date the thought may write: today, and the day he named
    let mut days = vec![today];
    let has_said = |day: &str| his.iter().any(|word| word.starts_with(day));
    days.extend([("yarin", 1), ("dun", -1)].into_iter().filter(|(named, _)| has_said(named)).map(|(_, ahead)| today.saturating_add(ahead.days())));
    days.extend((1..=7).map(|ahead| today.saturating_add(ahead.days())).filter(|day| has_said(weekday(*day))));
    let free_number = |number: &str| {
        his.iter().any(|word| word == number)
            || days.iter().any(|day| [day.day().to_string(), day.month().to_string(), day.year().to_string()].iter().any(|part| part == number))
    };
    let free_word = |word: &str| {
        said(word)
            || matches!(word, "bugun" | "yarin" | "dun")
            || days.iter().any(|day| MONTHS[usize::from(day.month().unsigned_abs()) - 1] == word || weekday(*day) == word)
    };
    let (mut is_after_his_name, mut in_brackets) = (false, false);
    line.split_whitespace().all(|word| {
        // what stands in brackets behind a name he said is free, letters and numbers alike
        let bracketed = in_brackets || (is_after_his_name && word.starts_with('('));
        in_brackets = bracketed && !word.contains(')');
        let folded = fold(word.split(['\'', '’']).next().unwrap_or_default());
        let folded = folded.trim();
        let is_capitalised = word.chars().find(|letter| letter.is_alphabetic()).is_some_and(char::is_uppercase);
        is_after_his_name = is_capitalised && !folded.is_empty() && said(folded);
        if bracketed {
            return true;
        }
        let numbers: Vec<&str> = word.split(|letter: char| !letter.is_ascii_digit()).filter(|part| !part.is_empty()).collect();
        if !numbers.iter().all(|number| free_number(number)) {
            return false;
        }
        !is_capitalised || folded.is_empty() || free_word(folded)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURELY: [&str; 30] = [
        "Yarın maç saat kaçta?",
        "Altının gramı ne kadar?",
        "Son deprem nerede oldu?",
        "Seçim sonuçları açıklandı mı?",
        "Ligde lider kim?",
        "Yeni film ne zaman çıkıyor?",
        "Film yönetmeni kim?",
        "Türkiye'nin nüfusu kaç?",
        "Fransa'nın başkenti neresi?",
        "Dünya Kupası'nı en son kim kazandı?",
        "bitcoin bugün ne kadar?",
        "Şarkı sözleri nasıl başlıyor?",
        "Yarın okullar tatil mi?",
        "Tren seferleri grevden etkilendi mi?",
        "Kitap yazarı kaç yaşında öldü?",
        "Olimpiyatlar nerede yapılıyor?",
        "Faiz kararı açıklandı mı?",
        "Maç hangi kanalda yayınlanacak?",
        "Dizi yeni sezonu ne zaman başlıyor?",
        "Şampiyon kim oldu?",
        "Bugün borsada ne oldu?",
        "Uçak biletleri yazın ucuzlar mı?",
        "Şehir nüfusu ne kadar?",
        "Nobel edebiyat ödülünü kim aldı?",
        "Yarınki maçın hakemi kim?",
        "Ürün Türkiye'de satılıyor mu?",
        "Rekor kimde?",
        "Başkan ne zaman konuşacak?",
        "Final ne zaman oynanacak?",
        "Kur bugün kaç?",
    ];

    /// Names of clubs, companies, artists and cities: a name no longer closes the gate.
    const NAMED: [&str; 20] = [
        "Galatasaray'ın maçı yarın saat kaçta?",
        "Fenerbahçe'nin son maçı kaç kaç bitti?",
        "Tesla hissesi bugün kaç dolar?",
        "Apple hissesi en son kaç dolardan kapandı?",
        "Sezen Aksu'nun yeni şarkısı ne zaman çıkıyor?",
        "Tarkan'ın yeni şarkısı ne zaman çıkıyor?",
        "İstanbul'da yarın hava nasıl?",
        "Ankara'da ezan saat kaçta?",
        "İzmir'de müze saat kaçta kapanıyor?",
        "Berlin'de uçuşlar grevden etkilendi mi?",
        "Paris'te deprem oldu mu?",
        "Londra borsası bugün nasıl kapandı?",
        "THY hissesi kaç lira?",
        "Asgari maaş ne kadar oldu?",
        "Ramazan bayramı ne zaman başlıyor?",
        "Vergi oranı ne kadar?",
        "Başbakan ne zaman konuşacak?",
        "Sınav sonuçları ne zaman açıklanacak?",
        "Yeni kanun ne zaman yürürlüğe giriyor?",
        "Uçuş seferleri bugün iptal mi?",
    ];

    /// A first name may pass surely now; these are for the searcher to refuse with "-".
    const FIRST_NAMES: [&str; 10] = [
        "Ahmet'in maçı ne zaman?",
        "Mehmet'in hissesi kaç lira?",
        "Ayşe'nin şarkısı ne zaman çıkıyor?",
        "Fatma'nın sınavı ne zaman?",
        "Ali'nin takımı ligde kaçıncı?",
        "Zeynep'in filmi ne zaman çıkıyor?",
        "Mustafa'nın maçı hangi kanalda?",
        "Elif'in romanı ne zaman çıkıyor?",
        "Hasan'ın hissesi kaç oldu?",
        "Merve'nin dizisi ne zaman başlıyor?",
    ];

    /// What he really asked on a phone, 2026-12-27.
    const REAL: [&str; 3] = ["2026 Nobel Edebiyat Ödülü'nü kim aldı?", "Tesla hissesi en son kaç dolardan kapandı?", "Ankara'da yarın hava nasıl?"];

    const TRAPS: [&str; 30] = [
        "Annem ne zaman aramıştı?",
        "Mesajlarımda ne yazıyordu?",
        "Yarın randevum saat kaçta?",
        "Bu fotoğraftaki kim?",
        "Şu uygulamayı açar mısın?",
        "Bana o şarkıyı çalar mısın?",
        "Kardeşime mesaj gönderir misin?",
        "Telefonumun şarjı kaç?",
        "Bugün kaç adım attım?",
        "O dediğim şeyi hatırlıyor musun?",
        "Ekranda ne yazıyor?",
        "Alarmlarım kaçta kurulu?",
        "Bu hafta kaç toplantım var?",
        "Babamın doğum günü ne zaman?",
        "Şifremi nereye kaydetmiştim?",
        "O videoyu kim göndermişti?",
        "Yarın hava nasıl, ona göre alarm kurar mısın?",
        "Maçı izlerken beni rahatsız etme, olur mu?",
        "Kardeşim nerede oturuyordu?",
        "Bu uygulamada bildirimler açık mı?",
        "Az önce ne demiştim?",
        "Bana yarınki programımı okur musun?",
        "O kişinin numarası kaçtı?",
        "Telefonum nerede?",
        "Bu şarkıyı kim söylüyor, listeme ekler misin?",
        "Evde süt var mıydı?",
        "O toplantı ne zaman ertelendi?",
        "Beni saat yedide uyandırır mısın?",
        "Karımın uçağı kaçta iniyor?",
        "Şu sayfada ne kadar indirim var?",
    ];

    #[test]
    fn surely_is_surely_and_a_trap_is_not() {
        for sentence in SURELY.into_iter().chain(NAMED).chain(FIRST_NAMES).chain(REAL) {
            assert!(surely(sentence, &[]), "{sentence}");
        }
        for sentence in TRAPS {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
    }

    #[test]
    fn pointing_and_a_name_he_has_told_close_the_gate() {
        for sentence in ["O filmin yönetmeni kim?", "O şarkının sözleri nasıl başlıyordu?", "O şehrin nüfusu ne kadar?", "Bu kitabın yazarı kim?", "Bu ürün satılıyor mu?", "En son ne zaman kar yağdı burada?"] {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
        // a capital no longer closes it, at the start or in the middle; the searcher refuses a private name
        assert!(surely("Ahmet'in maçı ne zaman?", &[]));
        assert!(surely("İstanbul'da maç ne zaman?", &[]));
        assert!(!surely("Deniz'in maçı saat kaçta?", &["Deniz".into()]));
        // lately alone opens nothing, and his own things close it in any person
        for sentence in [
            "Yarın toplantı ne zaman?",
            "Yarın doktor randevusu kaçta?",
            "Son mesaj ne zaman geldi?",
            "Bugün şifre ne?",
            "Ondan haber var mı?",
            "Onların maçı ne zaman?",
            "Bundan sonra maç ne zaman?",
            "Alarm kaçta kurulu?",
            "Kurye ne zaman gelecek?",
            "Maç saatini eklesene, kaçta?",
        ] {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
        // but a public thing in the third person, and a common word first, stay open
        assert!(surely("Türkiye'nin nüfusu kaç?", &[]));
        assert!(surely("Yarın maç saat kaçta?", &[]));
    }

    #[test]
    fn taken_only_when_nothing_was_added() {
        let today: Date = "2026-12-27".parse().expect("a day");
        // what he asked and what the thought wrote, on a phone, 2026-12-27: all three taken
        for (his, line) in [
            ("2026 Nobel Edebiyat Ödülü'nü kim aldı?", "2026 Nobel Edebiyat Ödülü'nü kim kazandı?"),
            ("Tesla hissesi en son kaç dolardan kapandı?", "Tesla (TSLA) hissesi en son işlem gününde kaç dolardan kapandı? Bugün 27 Aralık 2026."),
            ("Ankara'da yarın hava nasıl?", "Ankara'da yarın (28 Aralık 2026) hava nasıl olacak?"),
        ] {
            assert!(taken(line, his, today), "{line}");
        }
        let his = "Yarın maç saat kaçta?";
        for (line, is_taken) in [
            ("yarın maç saat kaçta", true),
            ("maç yarın kaçta", true),
            ("yarınki maçın saati", true),
            // words in small letters do not count, whatever the thought added among them
            ("yarın maç hangi kanalda", true),
            ("son maç kaç kaç bitti", true),
            // a capital or a number he did not say counts, out of the talk or the memory
            ("Galatasaray maçı yarın kaçta", false),
            ("İstanbul'da maç yarın kaçta", false),
            ("Ahmet ile maç yarın kaçta", false),
            ("maç yarın saat 19.30'da", false),
            ("maç 2027 yılında yarın kaçta", false),
            // brackets are free only behind a name he said: behind any other word they say which one is meant
            ("maç (Galatasaray) yarın kaçta", false),
            ("Galatasaray (GS) maçı yarın kaçta", false),
            // the date of today and of the day he named is free, weekday and all; another day is not
            ("Pazartesi 28 Aralık 2026 maç kaçta", true),
            ("Pazar 27 Aralık 2026 maç kaçta", true),
            ("Salı 29 Aralık 2026 maç kaçta", false),
        ] {
            assert_eq!(taken(line, his, today), is_taken, "{line}");
        }
        assert!(taken("Yarınki maç 28 Aralık'ta kaçta", "Yarınki maç kaçta?", today));
        assert!(taken("1 Ocak 2027 Cuma günü maç kaçta", "Cuma günkü maç kaçta?", today));
        assert!(!taken("2 Ocak 2027 maç kaçta", "Cuma günkü maç kaçta?", today));
        assert!(taken("Türkiye'nin nüfusu kaç", "Türkiye'nin nüfusu kaç?", today));
        assert!(!taken("Türkiye'nin 2027 nüfusu kaç", "Türkiye'nin nüfusu kaç?", today));
    }
}
