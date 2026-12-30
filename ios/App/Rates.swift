import Foundation
import Looks
import Reflex

/// What the European Central Bank says a euro is worth, once each working day: free, for everybody, and nothing about the owner goes
/// there.
actor Rates {
    private struct Table {
        /// "2026-12-24", the day they are of.
        let day: String
        let rates: [String: String]
        let asked: Date
    }

    enum Failure: Error, Equatable { case status(Int), unreadable }

    private static let source = URL(string: "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml")!
    /// New ones come in the afternoon, so those of the morning are not kept until night.
    private static let keepsFor: TimeInterval = 3 * 3600
    private static let pauses: [Duration] = [.milliseconds(200), .milliseconds(600)]
    /// In the time zone the day was read in, or it would be the day before in America.
    private static let date = Date.FormatStyle(locale: Locale(identifier: "tr_TR"), timeZone: .gmt).day().month(.wide)

    private var table: Table?

    func answer(_ exchange: Exchange) async throws -> String {
        let table = try await current()
        let rates = Dictionary(uniqueKeysWithValues: Exchange.Currency.allCases.compactMap { currency in table.rates[currency.rawValue].flatMap { Decimal(string: $0) }.map { (currency, $0) } })
        guard let day = try? Date(table.day, strategy: .iso8601.year().month().day()) else { throw Failure.unreadable }
        let answer = switch Language.now {
        case .turkish: exchange.answer(rates: rates, of: day.formatted(Self.date))
        case .english: exchange.englishAnswer(rates: rates, of: day.formatted(Self.date.locale(Language.now.locale)))
        }
        guard let answer else { throw Failure.unreadable }
        return answer
    }

    private func current() async throws -> Table {
        if let table, table.asked.timeIntervalSinceNow > -Self.keepsFor { return table }
        var pauses = Self.pauses[...]
        while true {
            do {
                let new = try await ask()
                table = new
                return new
            } catch {
                guard let pause = pauses.popFirst() else { throw error }
                try await Task.sleep(for: pause)
            }
        }
    }

    private func ask() async throws -> Table {
        let (data, response) = try await URLSession.shared.data(for: URLRequest(url: Self.source, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 2))
        if let status = (response as? HTTPURLResponse)?.statusCode, status != 200 { throw Failure.status(status) }
        let text = String(decoding: data, as: UTF8.self)
        let rates = text.matches(of: /currency='([A-Z]{3})' rate='([\d.]+)'/).map { (String($0.1), String($0.2)) }
        guard let day = text.firstMatch(of: /time='(\d{4}-\d{2}-\d{2})'/), !rates.isEmpty else { throw Failure.unreadable }
        return Table(day: String(day.1), rates: Dictionary(rates) { first, _ in first }, asked: .now)
    }
}
