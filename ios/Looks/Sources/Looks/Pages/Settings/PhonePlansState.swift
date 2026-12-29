/// One of the plans that this phone keeps by itself.
public struct PhonePlan: Identifiable, Equatable, Sendable {
    public let id: String
    public let task: String
    /// "Her gün 08.00"
    public let when: String

    public init(id: String, task: String, when: String) {
        self.id = id
        self.task = task
        self.when = when
    }
}

/// A plan whose time has come. The phone cannot begin it by itself: iOS says that it is time, and he starts it.
public struct DuePlan: Identifiable, Equatable, Sendable {
    public let plan: PhonePlan
    /// From then on it is not done any more this time: "08.30".
    public let until: String

    public var id: String { plan.id }

    public init(plan: PhonePlan, until: String) {
        self.plan = plan
        self.until = until
    }
}

/// A time of a plan of which he has to hear, for two days.
public struct PlanTrouble: Identifiable, Equatable, Sendable {
    public enum Kind: Equatable, Sendable {
        /// He did not start it in time.
        case missed
        /// It was begun and broke off, and nobody knows what came of it.
        case uncertain
    }

    public let id: String
    public let task: String
    /// "Bugün 08.00"
    public let at: String
    public let kind: Kind

    public init(id: String, task: String, at: String, kind: Kind) {
        self.id = id
        self.task = task
        self.at = at
        self.kind = kind
    }

    var text: String {
        switch kind {
        case .missed: localized("\(at) · Başlatılmadı, o sefer yapılmadı")
        case .uncertain: localized("\(at) · Yarıda kaldı, yapılmış olabilir. Yeniden istemeden önce bak")
        }
    }
}

/// The page "Planlananlar" of a phone that works alone, as a plain value.
public struct PhonePlansState: Equatable, Sendable {
    public var due: [DuePlan]
    public var troubles: [PlanTrouble]
    /// All of them, also those that are due.
    public var plans: [PhonePlan]
    /// What the Mac had planned when it left. Nobody does it now.
    public var atTheMac: [ForLater]
    /// Whether iOS may show him that a time has come.
    public var canTell: Bool

    public init(due: [DuePlan], troubles: [PlanTrouble], plans: [PhonePlan], atTheMac: [ForLater], canTell: Bool) {
        self.due = due
        self.troubles = troubles
        self.plans = plans
        self.atTheMac = atTheMac
        self.canTell = canTell
    }

    var isEmpty: Bool { due.isEmpty && troubles.isEmpty && plans.isEmpty && atTheMac.isEmpty }

    /// One that stands above, ready to be started, is not listed again. While he edits the list all of them are there, because he may want to take away that one.
    func listed(isEditing: Bool) -> [PhonePlan] { isEditing ? plans : plans.filter { plan in !due.contains { $0.plan == plan } } }

    /// What follows from it that only he can start them.
    var note: String { (canTell ? localized("Zamanı gelince haber veririm, sen başlatırsın.") : localized("Zamanı gelince buradan başlat.")) + " " + localized("30 dakika içinde başlatmazsan o sefer yapılmaz.") }
}
