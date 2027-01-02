import Foundation

/// What stands around the field of a chat.
public struct ComposerState: Equatable, Sendable {
    /// Who thinks in this chat.
    public struct Thinker: Hashable, Sendable {
        /// "Opus 5.6".
        public let name: String
        /// How much it thinks, such as "Yüksek". Nil where there is nothing to choose.
        public let effort: String?

        public init(name: String, effort: String?) {
            self.name = name
            self.effort = effort
        }
    }

    /// The other chats, for the page of a new one.
    public struct Others: Hashable, Sendable {
        public let underWay: Int
        /// So many of them only the owner can go on with.
        public let asking: Int

        public init(underWay: Int, asking: Int) {
            self.underWay = underWay
            self.asking = asking
        }

        public static let none = Others(underWay: 0, asking: 0)
    }

    public var thinker: Thinker
    /// When nothing will be asked any more, as it is to be read: "14.30". Nil while everything is asked as usual.
    public var fullTrust: String?
    /// What goes along with the next words. Its menu is that of iOS, so `choosing` never comes here.
    public var tray: AttachmentTray
    public var others: Others
    /// He may go on speaking without a touch.
    public var listensOn: Bool

    public init(thinker: Thinker, fullTrust: String?, tray: AttachmentTray, others: Others, listensOn: Bool) {
        self.thinker = thinker
        self.fullTrust = fullTrust
        self.tray = tray
        self.others = others
        self.listensOn = listensOn
    }
}

/// What can be done with a chat as a whole.
public enum ChatDeed: Sendable { case rename, move, delete }

/// What the page of a chat asks of the app. Its rows keep the actions they were drawn with, so none of them may hold on to a value that changes while the same chat
/// is shown.
@MainActor
public struct ChatActions {
    let back: () -> Void
    let manage: (ChatDeed) -> Void
    /// The picture of how it was done.
    let openSteps: () -> Void
    /// What is written is a request, goes into one or answers the card: the app knows. It empties the draft, too.
    let send: () -> Void
    /// Ends what is under way, or listening without doing anything.
    let stop: () -> Void
    /// Begins to listen, and ends it once he has said what he wants.
    let talk: () -> Void
    /// The key of the card that was pressed.
    let answer: (Bool) -> Void
    let attach: (AttachmentTray.Action) -> Void
    let openVault: () -> Void
    let chooseThinker: () -> Void
    let endFullTrust: () -> Void
    /// The list with what else is under way.
    let openOthers: () -> Void
    /// Takes an answer along.
    let copy: (String) -> Void
    let readAloud: (String) -> Void
    /// Ends the voice.
    let hush: () -> Void
    /// The places of the last answer.
    let showOnMap: () -> Void
    /// The bytes of a picture, or nil if it is no longer kept. Asked for when it comes into sight.
    let picture: @MainActor (ChatPicture) async -> Data?

    public init(
        back: @escaping () -> Void, manage: @escaping (ChatDeed) -> Void, openSteps: @escaping () -> Void, send: @escaping () -> Void, stop: @escaping () -> Void,
        talk: @escaping () -> Void, answer: @escaping (Bool) -> Void, attach: @escaping (AttachmentTray.Action) -> Void, openVault: @escaping () -> Void,
        chooseThinker: @escaping () -> Void, endFullTrust: @escaping () -> Void, openOthers: @escaping () -> Void,
        copy: @escaping (String) -> Void, readAloud: @escaping (String) -> Void, hush: @escaping () -> Void, showOnMap: @escaping () -> Void, picture: @escaping @MainActor (ChatPicture) async -> Data?
    ) {
        self.back = back
        self.manage = manage
        self.openSteps = openSteps
        self.send = send
        self.stop = stop
        self.talk = talk
        self.answer = answer
        self.attach = attach
        self.openVault = openVault
        self.chooseThinker = chooseThinker
        self.endFullTrust = endFullTrust
        self.openOthers = openOthers
        self.copy = copy
        self.readAloud = readAloud
        self.hush = hush
        self.showOnMap = showOnMap
        self.picture = picture
    }

    /// For a picture of the page, which nobody can press.
    public static let none = ChatActions(
        back: {}, manage: { _ in }, openSteps: {}, send: {}, stop: {}, talk: {}, answer: { _ in }, attach: { _ in }, openVault: {}, chooseThinker: {}, endFullTrust: {}, openOthers: {},
        copy: { _ in }, readAloud: { _ in }, hush: {}, showOnMap: {}, picture: { _ in nil }
    )
}
