import Foundation
import Testing

@testable import Looks

@Suite("The vault")
struct VaultTests {
    @Test("only a password is a secret, and the parts of one kind have names of their own", arguments: VaultKind.allCases)
    func parts(kind: VaultKind) {
        #expect(kind.parts(like: []).filter(\.isSecret).map(\.name) == (kind == .login ? ["parola"] : []))
        #expect(Set(kind.parts(like: []).map(\.name)).count == kind.parts(like: []).count)
    }

    @Test("names begin with Turkish capitals")
    func titles() { #expect(["şehir", "ilçe", "üst beden"].map(\.asTitle) == ["Şehir", "İlçe", "Üst beden"]) }

    @Test("a question from before the vault is still read, and one that opens it says what")
    func inquiry() throws {
        let read = { (more: String) in try JSONDecoder().decode(Inquiry.self, from: Data(#"{"question":"q","place":"p","content":"c","yes":"y"\#(more)}"#.utf8)) }
        #expect(try read("").vault == nil && read(#","vault":"Mercan Market""#).vault == "Mercan Market")
    }

    @Test("an entry keeps the names it was written with, and a password stays a secret in the other language")
    func otherLanguage() {
        for (language, kept, secret) in [(Language.english, ["kullanıcı adı", "parola"], "parola"), (.turkish, ["username", "password"], "password"), (.english, ["parola"], "parola"), (.english, [], "password")] {
            Language.$rehearsed.withValue(language) {
                let parts = VaultKind.login.parts(like: kept)
                #expect(Set(kept).isSubset(of: parts.map(\.name)) && parts.filter(\.isSecret).map(\.name) == [secret])
            }
        }
    }
}
