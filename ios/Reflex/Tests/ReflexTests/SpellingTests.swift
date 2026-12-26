import Testing

@testable import Reflex

@Suite("Names as the contacts write them")
struct SpellingTests {
    private let spelling = Spelling(names: ["Julia Virtanen", "Jukka", "Jani Mäkelä", "Eliisa", "Jari", "Ayşe Yılmaz", "Yusuf", "Johanna", "Yohanna", "Ali", "Ev"])

    @Test(arguments: [
        ("Yulia'yı ara", "Julia'yı ara"), ("Yulia’ya WhatsApp'tan geliyorum yaz", "Julia’ya WhatsApp'tan geliyorum yaz"),
        ("Yarın Yulia Virtanen ile toplantı", "Yarın Julia Virtanen ile toplantı"), ("Yuka'yı ara.", "Jukka'yı ara."),
        ("Yani'yi ara", "Jani'yi ara"), ("Bay Mekele'yi ara", "Bay Mäkelä'yi ara"), ("Elisa'ya yaz", "Eliisa'ya yaz"),
    ])
    func heard(said: String, meant: String) { #expect(spelling.corrected(said) == meant) }

    /// Words that only sound like a name, names that are right, and two people nobody can tell apart.
    @Test(arguments: ["Yani yarın gelmiyorum", "Bu yani olmaz", "Yarı fiyatına bilet ara", "Julia'yı ara", "Ayşe'yi ara", "Hülya'yı ara", "Yohanna'yı ara", "Johanna'yı ara", "Aliye'yi ara", "Saat 7'de uyandır", "", "  iki  boşluk "])
    func leftAlone(said: String) { #expect(spelling.corrected(said) == said) }

    @Test func theRecognizerIsToldWhatIsWrittenOtherwise() {
        #expect(spelling.spoken == ["Mekele", "Yani", "Yari", "Yukka", "Yulia"])
        #expect(Spelling(names: []).corrected("Yulia'yı ara") == "Yulia'yı ara")
    }
}
