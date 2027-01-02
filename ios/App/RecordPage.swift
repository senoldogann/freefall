import Looks
import SwiftUI

/// The page "Kamera kaydı": writes video and sound into one file and carries on when the screen is locked.
struct RecordPage: View {
    private let recorder = Recorder.shared
    @State private var front = false

    var body: some View {
        PageScreen("Kamera kaydı") {
            PageGroup(nil, note: "Ekranı kilitleyince kamera ve ses kaydı durmaz: sessiz bir ses döngüsü uygulamayı uyumaktan alıkoyar.") {
                if recorder.isRecording {
                    WaitingRow(RowLabel("Kaydediliyor").sign(.camera).detail("Ekranı kilitleyebilirsin; kayıt sürer."))
                    ButtonRow(RowLabel("Kaydı durdur").sign(.stop).action("Durdur")) { recorder.end() }
                } else {
                    ButtonRow(RowLabel("Kaydı başlat").sign(.camera).action("Başlat")) { Task { await recorder.begin(front: front) } }
                }
            }
            PageGroup("Kamera") {
                ChoiceRow(RowLabel("Arkadaki kamera").sign(.camera), isChosen: !front) { front = false }
                    .disabled(recorder.isRecording)
                ChoiceRow(RowLabel("Öndeki kamera").sign(.camera), isChosen: front) { front = true }
                    .disabled(recorder.isRecording)
            }
            PageGroup("Kayıtlar") {
                ValueRow(
                    RowLabel("Telefondaki kayıt").sign(.list).value("\(recorder.savedCount) dosya")
                        .detail("Dosyalar → Freefall → Kayitlar klasörü")
                )
            }
        }
        .alert(
            "Kayıt", isPresented: .constant(recorder.problem != nil), presenting: recorder.problem
        ) { _ in
            Button("Tamam") { recorder.hush() }
        } message: { Text($0) }
    }
}