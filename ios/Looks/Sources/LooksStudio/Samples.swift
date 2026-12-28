import Looks

/// Invented moments of the app, one for every phase. All names and texts are made up.
public enum Samples {
    public static let level = 0.55
    /// A moment in which nothing that circles points straight up.
    public static let time = 1000.3

    public static func home(_ phase: Phase) -> HomeState {
        let notices: [Notice] = switch phase {
        case .idle: [.noMac]
        case .working: [.fullTrust(end: "bitiş 14:30")]
        default: []
        }
        return HomeState(flight: flight(phase), notices: notices, needsPermission: false, hasPast: phase == .landed || phase == .failed)
    }

    /// The first start: nothing is allowed, nothing is connected, nothing was asked.
    public static let firstStart = HomeState(flight: flight(.idle), notices: [.noMac], needsPermission: true, hasPast: false)

    /// As the app is opened most of the time: connected, and used before.
    public static let used = HomeState(flight: flight(.idle), notices: [], needsPermission: false, hasPast: true)

    /// Another VPN has switched the phone's own way off.
    public static let replaced = HomeState(flight: flight(.idle), notices: [.replaced(worksOutside: true)], needsPermission: false, hasPast: true)

    /// Everything at once, and an answer that takes many lines. It has to be read by scrolling, not cut off.
    public static let crowded = HomeState(
        flight: Flight(
            phase: .landed, altitude: 0, heard: "Bugün neler var, akşam hava nasıl olacak ve yarın için alarmım kurulu mu?",
            status: "Üç randevun var: 09.30'da diş hekimi, 13.00'te Elif'le öğle yemeği, 17.45'te veli toplantısı. Akşam yağmur bekleniyor, eve dönerken trafik yoğun olabilir. Yarın sabah için alarmın 07.00'ye kurulu.",
            inquiry: nil
        ),
        notices: [.warning(ending), .fullTrust(end: "sen bitirene kadar")], needsPermission: true, hasPast: true
    )

    /// A request of several steps that waits for the owner, with every state a step can have.
    public static func job(_ phase: Phase) -> HomeState {
        var state = home(phase)
        state.notices = []
        state.flight.heard = "Yarınki yemeğe gelen herkese iptal yaz ve rezervasyonu sil"
        state.flight.altitude = 0.5
        if phase == .working { state.flight.status = "3/7 · WhatsApp" }
        state.steps = [
            JobStep(title: "Takvimdeki yemeğe kimler geliyor", state: .done),
            JobStep(title: "Ali'ye yarınki yemeğin iptal olduğunu, başka bir gün haber vereceğimi yaz", state: .running),
            JobStep(title: "Ayşe'ye yemeğin iptal olduğunu yaz", state: .parked),
            JobStep(title: "Mehmet'e yemeğin iptal olduğunu yaz", state: .waiting),
            JobStep(title: "Restorandaki rezervasyonu sil", state: .failed),
            JobStep(title: "Yemeği takvimden sil", state: .unsure),
            JobStep(title: "İptal olduğunu not et", state: .skipped),
        ]
        return state
    }

    /// As the Mac says it (mac/src/core/account.rs).
    public static let ending = "Mac'indeki Claude oturumunun son günü 1 Ocak. Yenilemek için Mac'te Terminal'i açıp claude auth login yaz."

    public static func flight(_ phase: Phase) -> Flight {
        switch phase {
        case .idle: Flight(phase: phase, altitude: 0, heard: "", status: "", inquiry: nil)
        case .listening: Flight(phase: phase, altitude: 1, heard: "Yarın sabah yediye alarm kur ve", status: "", inquiry: nil)
        case .working: Flight(phase: phase, altitude: 0.43, heard: "Ali'ye geliyorum yaz", status: "WhatsApp açılıyor", inquiry: nil)
        case .asking: Flight(phase: phase, altitude: 0.2, heard: "Ali'ye geliyorum yaz", status: inquiry.question, inquiry: inquiry)
        case .landed: Flight(phase: phase, altitude: 0, heard: "Yarın hava nasıl olacak?", status: "Yarın Oulu'da kar var. En yüksek 2°, en düşük -1°.", inquiry: nil)
        case .failed: Flight(phase: phase, altitude: 0.5, heard: "Netflix'i aç", status: "Mac'ine ulaşamadım, isteğini göndermedim. Bir daha söyle.", inquiry: nil)
        }
    }

    public static func island(_ phase: Phase, _ outfit: Outfit) -> IslandState {
        let flight = flight(phase)
        let text = phase == .listening ? flight.heard : flight.status
        return IslandState(phase: phase, text: text, altitude: flight.altitude, inquiry: flight.inquiry, outfit: outfit, doing: phase == .working ? .searching : nil)
    }

    public static let inquiry = Inquiry(
        question: "Göndereyim mi?", place: "Ali, WhatsApp",
        content: "Yarın akşam yedide sizde oluruz, gelirken bir şey getirelim mi?", yes: "Gönder", no: "Vazgeç"
    )

    /// Long answers of every kind: a day, a list with distances, a recipe, steps, and nothing but prose.
    public static let answers: [(name: String, state: HomeState)] = [
        ("day", "Bugün neler var, akşam hava nasıl, yarın alarmım kurulu mu?", "Üç randevun var, akşam yağmurlu. 09.30'da diş hekimi, Merkez Kliniği, 2. kat. 13.00'te Elif'le öğle yemeği, Liman Lokantası. 17.45'te veli toplantısı, okulda B salonu. En yüksek 4°, en düşük -1°. Eve dönerken trafik yoğun olabilir, toplantıdan sonra 25 dakika sürer. Yarın sabah için alarmın 07.00'ye kurulu."),
        ("list", "Yakınımdaki açık eczaneleri söyle", "En yakını Merkez Eczanesi, 350 metre. Açık yedi eczane daha var: Çınar Eczanesi, 600 m, 20.00'ye kadar; İstasyon Eczanesi, 900 m, 22.00'ye kadar; Güneş Eczanesi, 1,2 km, 20.00'ye kadar; Liman Eczanesi, 1,4 km, 21.00'e kadar; Park Eczanesi, 1,9 km, 19.00'a kadar; Şifa Eczanesi, 2,3 km, gece yarısına kadar; Üniversite Eczanesi, 3,1 km, 21.00'e kadar."),
        ("recipe", "Mercimek çorbası nasıl yapılır?", "Mercimek çorbası 35 dakikada hazır. Malzemeler: 1,5 su bardağı kırmızı mercimek, 1 soğan, 1 havuç, 2 yemek kaşığı tereyağı, 7 su bardağı su, tuz.\nYapılışı:\n1. Soğanı ve havucu tereyağında kavur, 5 dakika.\n2. Mercimeği ve suyu koy, kapağı kapalı kısık ateşte pişir, 25 dakika.\n3. Blenderdan geçir, limonla servis et.\nKoyu gelirse sıcak su ekle. Buzdolabında kapalı kapta üç gün durur."),
        ("prose", "Kuzey ışıkları neden oluşur?", "Güneşten gelen parçacıklar havayı ısıtır. Güneş sürekli elektrik yüklü parçacıklar saçar, Dünya'nın manyetik alanı da bunları kutuplara doğru yönlendirir. Parçacıklar yüz kilometre kadar yukarıda oksijen ve azota çarpar. Yeşil ve kırmızı ışık oksijenden, mavi ve mor ışık azottan gelir. Görmek için gökyüzü karanlık ve açık olmalı, en iyi zaman eylülle mart arasında gece yarısına yakın saatlerdir."),
    ].map { name, question, text in
        var state = HomeState(flight: Flight(phase: .landed, altitude: 0, heard: question, status: text, inquiry: nil), notices: [], needsPermission: false, hasPast: true)
        // what is on a map has one more key below it
        state.hasPlaces = name == "list"
        return (name, state)
    }

    /// The same, but nearly everything else is there as well.
    public static let crowdedAnswer: HomeState = {
        var state = crowded
        state.flight = answers[0].state.flight
        state.isReading = true
        return state
    }()
}
