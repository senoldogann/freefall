import Foundation
import Testing

@testable import Reflex

@Suite("Links with somebody's number in them")
struct DialTests {
    @Test(arguments: [
        ("whatsapp://send?phone=90555&text=Geliyorum%20şimdi", "whatsapp://send?phone=90555&text=Geliyorum%20%C5%9Fimdi"),
        ("maps://?daddr=Kadıköy%20İskele&dirflg=d", "maps://?daddr=Kad%C4%B1k%C3%B6y%20%C4%B0skele&dirflg=d"),
        ("sms:+90555&body=yüzde 50% indirim", "sms:+90555&body=y%C3%BCzde%2050%25%20indirim"), ("tel:+90555", "tel:+90555"),
    ])
    func escaped(link: String, written: String) {
        #expect(Dial.escaped(link) == written)
        #expect(URL(string: written, encodingInvalidCharacters: false)?.absoluteString == written)
    }

    @Test(arguments: [("+90 212 555 12 34,101", "+902125551234"), ("0212 555 12 34 ext. 5", "02125551234"), ("(0555) 123-45-67", "05551234567"), ("0212 555 12 34;9#", "02125551234")])
    func digits(number: String, dialled: String) { #expect(Dial.digits(number) == dialled) }

    @Test func names() {
        #expect(Dial.isCalled("Ali", ["Ali Kaya", ""]) && Dial.isCalled("ışıl", ["Işıl Demir"]) && Dial.isCalled("Kaya Ali", ["Ali Kaya"]))
        #expect(!Dial.isCalled("Ali", ["Aliye Kaya", "", "Aliye"]) && !Dial.isCalled("", ["Ali"]))
    }
}
