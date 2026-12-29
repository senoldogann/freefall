# What Safari says of the site that is open

The vault (`mac/src/core/vault.rs`) writes a login only on the site it is kept for, so it has to read that from Safari and not from the page. Measured 2026-12-29 in a light
simulator with iOS 27.2 in Turkish on an iPhone 17 Pro, read with XCUITest, which only looked. Not tried yet on the phone, nor with the bar above or with several tabs.

| Page | The bar |
|---|---|
| https | a text field "Adres" (`TabBarItemTitle`, not of the page), its value a mark for the direction of writing and the whole host: "\u{200e}the-internet.herokuapp.com" |
| http | the same field, its value "güvenli değil, \u{200e}" and the host |
| any, while the keyboard is up | no address at all. Above the keyboard stands a bar with "Önceki", "Sonraki" and "Bitti"; after "Bitti" the address is there again |

So the second field of a page to sign in could never be filled without pressing "Bitti" first. A frame of another site inside a page is not told by any of this.
