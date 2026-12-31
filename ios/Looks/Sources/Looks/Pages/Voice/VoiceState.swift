/// All that the page "Ses" shows, as a plain value.
public struct VoiceState: Equatable, Sendable {
    /// Whether anything is said aloud.
    public var isLoud: Bool
    /// Whether what stands in the island while it works is said, too.
    public var saysSteps: Bool
    /// Whether he can go on speaking after an answer without calling again.
    public var listensOn: Bool
    /// Whether the phrase that iOS listens for starts Freefall.
    public var hearsPhrase: Bool
    /// Those that are on this phone.
    public var voices: [VoiceEntry]
    /// The chosen one, which may have gone from the phone.
    public var chosen: VoiceEntry
    /// The one that is just saying who it is.
    public var speaking: VoiceEntry.ID?
    /// While Freefall works or listens, no voice can introduce itself.
    public var isBusy: Bool

    public init(isLoud: Bool, saysSteps: Bool, listensOn: Bool, hearsPhrase: Bool, voices: [VoiceEntry], chosen: VoiceEntry, speaking: VoiceEntry.ID?, isBusy: Bool) {
        self.isLoud = isLoud
        self.saysSteps = saysSteps
        self.listensOn = listensOn
        self.hearsPhrase = hearsPhrase
        self.voices = voices
        self.chosen = chosen
        self.speaking = speaking
        self.isBusy = isBusy
    }

    /// What the owner has to know, or else there would be silence without a reason.
    var problem: String? {
        guard !voices.contains(where: { $0.id == chosen.id }) else { return nil }
        return localized("Seçtiğin ses bu telefonda yok: \(chosen.name). Başka birini seç.")
    }

    var listeningNote: String {
        switch (hearsPhrase, listensOn) {
        case (true, true): localized("Bir sözle çağırmak için “Freefall'a seslen” kestirmesini kur: Düğmelerle başlat.")
        case (true, false): localized("Cevaptan sonra mikrofonu kapatırım, yeni istek için beni yeniden çağırırsın.")
        case (false, true): localized("Yalnızca düğmeyle başlarım, cevaptan sonra 30 saniye daha dinlerim.")
        case (false, false): localized("Yalnızca düğmeye bastığında dinlerim.")
        }
    }

    var note: String {
        if isBusy { return localized("Şu an iş sürüyor, bitince dinleyebilirsin.") }
        return localized("Sesler telefonun içinde üretilir, söylediklerim hiçbir yere gönderilmez.")
    }
}

/// A voice that can be chosen.
public struct VoiceEntry: Identifiable, Hashable, Sendable {
    public let id: String
    let name: String
    /// How it sounds, in two or three words.
    let character: String

    public init(id: String, name: String, character: String) {
        self.id = id
        self.name = name
        self.character = character
    }
}

/// What the owner can do on the page "Ses".
@MainActor
public struct VoiceActions {
    let setLoud: (Bool) -> Void
    let setSaysSteps: (Bool) -> Void
    let setListensOn: (Bool) -> Void
    let setHearsPhrase: (Bool) -> Void
    let choose: (VoiceEntry) -> Void
    /// Lets a voice say who it is, without choosing it.
    let listen: (VoiceEntry) -> Void
    let hush: () -> Void

    public init(
        setLoud: @escaping (Bool) -> Void, setSaysSteps: @escaping (Bool) -> Void, setListensOn: @escaping (Bool) -> Void, setHearsPhrase: @escaping (Bool) -> Void,
        choose: @escaping (VoiceEntry) -> Void, listen: @escaping (VoiceEntry) -> Void, hush: @escaping () -> Void
    ) {
        self.setLoud = setLoud
        self.setSaysSteps = setSaysSteps
        self.setListensOn = setListensOn
        self.setHearsPhrase = setHearsPhrase
        self.choose = choose
        self.listen = listen
        self.hush = hush
    }

    /// For a picture, which nobody can press.
    public static let none = VoiceActions(setLoud: { _ in }, setSaysSteps: { _ in }, setListensOn: { _ in }, setHearsPhrase: { _ in }, choose: { _ in }, listen: { _ in }, hush: {})
}
