import Foundation

/// Says a length, weight or whatever else can be measured in another unit: "5 mil kaç kilometre", "100 fahrenheit kaç derece".
enum Measure {
    private enum Kind { case length, mass, volume, area, time, heat }

    private struct Unit {
        let kind: Kind
        /// How the answer calls it.
        let name: String
        /// How many of the basic unit of its kind it is, and where its scale begins. Only heat does not begin at nought.
        let size: Decimal
        let start: Decimal
        /// Without Turkish letters, the usual name first.
        let said: [String]
    }

    private static let all: [Unit] = {
        let unit = { (kind: Kind, name: String, size: String, said: [String]) in Unit(kind: kind, name: name, size: Decimal(string: size)!, start: 0, said: said) }
        return [
            unit(.length, "milimetre", "0.001", ["milimetre", "mm", "milim"]), unit(.length, "santimetre", "0.01", ["santimetre", "santim", "cm"]),
            unit(.length, "metre", "1", ["metre", "m"]), unit(.length, "kilometre", "1000", ["kilometre", "km"]),
            unit(.length, "inç", "0.0254", ["inc", "inch", "parmak"]), unit(.length, "feet", "0.3048", ["feet", "fit", "ft", "foot", "ayak"]),
            unit(.length, "yarda", "0.9144", ["yarda", "yard"]), unit(.length, "deniz mili", "1852", ["deniz mili"]), unit(.length, "mil", "1609.344", ["mil"]),
            unit(.mass, "miligram", "0.001", ["miligram", "mg"]), unit(.mass, "gram", "1", ["gram", "gr", "g"]), unit(.mass, "kilo", "1000", ["kilo", "kilogram", "kg"]),
            unit(.mass, "ton", "1000000", ["ton"]), unit(.mass, "ons", "28.349523125", ["ons", "ounce", "oz"]), unit(.mass, "libre", "453.59237", ["libre", "pound", "paund", "lb"]),
            unit(.volume, "mililitre", "0.001", ["mililitre", "ml"]), unit(.volume, "santilitre", "0.01", ["santilitre", "cl"]), unit(.volume, "litre", "1", ["litre", "lt", "l"]),
            unit(.volume, "metreküp", "1000", ["metrekup", "metre kup", "m3", "m³"]), unit(.volume, "galon", "3.785411784", ["galon"]),
            unit(.volume, "su bardağı", "0.2", ["su bardagi"]), unit(.volume, "çay bardağı", "0.1", ["cay bardagi"]), unit(.volume, "yemek kaşığı", "0.015", ["yemek kasigi"]),
            unit(.volume, "tatlı kaşığı", "0.01", ["tatli kasigi"]), unit(.volume, "çay kaşığı", "0.005", ["cay kasigi"]),
            unit(.area, "metrekare", "1", ["metrekare", "metre kare", "m2", "m²"]), unit(.area, "dönüm", "1000", ["donum", "dekar"]), unit(.area, "hektar", "10000", ["hektar"]),
            unit(.area, "kilometrekare", "1000000", ["kilometrekare", "kilometre kare", "km2", "km²"]), unit(.area, "akre", "4046.8564224", ["akre", "acre"]),
            unit(.time, "saniye", "1", ["saniye", "sn"]), unit(.time, "dakika", "60", ["dakika", "dk", "dakka"]), unit(.time, "saat", "3600", ["saat"]),
            unit(.time, "gün", "86400", ["gun"]), unit(.time, "hafta", "604800", ["hafta"]), unit(.time, "yıl", "31536000", ["yil", "sene"]),
            Unit(kind: .heat, name: "derece", size: 1, start: 0, said: ["derece", "santigrat", "celsius", "selsiyus", "santigrat derece", "derece santigrat", "°c", "°"]),
            Unit(kind: .heat, name: "fahrenheit", size: Decimal(string: "0.55555555555555555555")!, start: -32, said: ["fahrenheit", "fahrenayt", "fahrenhayt", "derece fahrenheit", "fahrenheit derece", "°f"]),
            Unit(kind: .heat, name: "kelvin", size: 1, start: Decimal(string: "-273.15")!, said: ["kelvin", "derece kelvin"]),
        ]
    }()

    private static let asking: Set<String> = ["eder", "ediyor", "yapar", "yapiyor", "olur", "oluyor", "peki", "tir", "dir"]
    private static let it = ["yi", "yu", "ni", "nu", "i", "u"], to = ["ye", "ya", "ne", "na", "e", "a"]

    static func answer(to all: [Word]) -> String? {
        guard all.contains(where: { ["kac", "cevir", "donustur"].contains($0.plain) }) else { return nil }
        let said = all.filter { !asking.contains($0.plain) }
        guard let amount = Amount(at: 0, in: said) else { return nil }
        // "5km" is a number with an ending to whoever splits words
        var rest = said.dropFirst(amount.length).map(\.plain)
        if let ending = amount.ending { rest.insert(ending, at: 0) }
        if rest.count > 2, let turn = rest.last, ["cevir", "donustur"].contains(turn) {
            // "10 mili kilometreye çevir"
            for cut in 1..<rest.count - 1 {
                if let from = unit(rest[..<cut], endings: it + [""]), let into = unit(rest[cut..<rest.count - 1], endings: to) { return answer(amount.value, from, into) }
            }
            return nil
        }
        guard let how = rest.firstIndex(of: "kac"), let from = unit(rest[..<how], endings: [""]), let into = unit(rest[(how + 1)...], endings: ["", "dir", "tir"]) else { return nil }
        return answer(amount.value, from, into)
    }

    private static func unit(_ said: some Collection<String>, endings: [String]) -> Unit? {
        let text = said.joined(separator: " ")
        return endings.lazy.compactMap { ending in
            text.hasSuffix(ending) ? all.first { $0.said.contains(String(text.dropLast(ending.count))) } : nil
        }.first
    }

    private static func answer(_ amount: Decimal, _ from: Unit, _ into: Unit) -> String? {
        guard from.kind == into.kind, from.name != into.name else { return nil }
        let value = (amount + from.start) * from.size / into.size - into.start
        return "\(Turkish.amount(amount)) \(from.name), \(Turkish.amount(value)) \(into.name) eder."
    }
}
