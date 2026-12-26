import Looks
import SwiftUI

/// Every part that pages are built from, for whoever builds one.
@MainActor
enum KitSamples {
    static func all(wearing taste: Taste) -> [PageSample] {
        [
            PageSample("kit", bar: .backAndSave) {
                PageScreen("Parçalar") {
                    PageGroup {
                        HeroRow(.globe, title: "HeroRow", detail: "Sayfanın en önemli bilgisi, tek cümle.", tone: .calm)
                        SwitchRow("SwitchRow", isOn: .constant(true))
                    }
                    PageGroup { StatusLine(.warning, "StatusLine: Beyin Mac'inden çalışır. Ona bağlanınca değiştirebilirsin.", tone: .urgent) }
                    PageGroup("Seçenekler", note: "PageGroup'un notu: yalnızca sonucu olan bir seçimde, tek kısa cümle.") {
                        ChoiceRow(RowLabel("ChoiceRow").detail("Seçili olanın onay işareti var"), isChosen: true) {}
                        ChoiceRow("ChoiceRow", isChosen: false) {}
                        PickRow("PickRow", options: ["30 dakika", "Bugün"], choice: .constant("30 dakika")) { $0 }
                    }
                    PageGroup("İşaretli satırlar") {
                        LinkRow(RowLabel("LinkRow").sign(.brain).value("Değeri"), to: "page")
                        LinkRow(RowLabel("LinkRow, uzun adı olan").sign(.shield).urgent("Dikkat isteyen değer"), to: "page")
                        ValueRow(RowLabel("ValueRow").sign(.clock).value("14.30").detail("İkinci satırı"))
                        SwitchRow(RowLabel("SwitchRow").sign(.voice), isOn: .constant(false))
                        WaitingRow(RowLabel("WaitingRow").sign(.search))
                    }
                    PageGroup("Yazılacaklar") {
                        FieldRow("FieldRow", text: .constant(""))
                        SecretRow("SecretRow", text: .constant(""))
                        ButtonRow("ButtonRow") {}
                        ButtonRow(RowLabel("ButtonRow").action("Ne yapacağı")) {}
                        ButtonRow("ButtonRow, kapalı") {}.disabled(true)
                    }
                    PageGroup("Silinecekler") {
                        RemovableRow(RowLabel("RemovableRow").detail("Kaydırınca silinir"), isEditing: false) {}
                        RemovableRow(RowLabel("RemovableRow").detail("Düzenlerken silme düğmesi"), isEditing: true) {}
                    }
                    PageGroup { DangerRow("DangerRow") {} }
                    MainButton("MainButton") {}
                    PageNote("PageNote: henüz bir şey yokken ne denebileceği.")
                }
            },
        ]
    }
}
