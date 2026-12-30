# Task: one purchase, one question, and the card says where

Branch: `claude/one-question`

## Why

On 2026-12-30 the agent ordered in two public shops for practising (`benchmark/others.json`, P01 and P02). Both orders were right, but for one of them the owner was asked "Should I pay?" three times: at "Checkout" in the basket, at "Checkout as Guest", and at the last "Confirm". Only the last one took the order. Whoever is asked three times stops
reading the cards. And the cards did not say what he has to know:

    Should I pay? / Information, Safari / Checkout · 148.00 · 0.00
    Should I pay? / Payment, Safari / Check payment · v2.5 | Built 2026-12-27 | Angular 20.0.5

"Information" is a heading of the footer; the heading of the page, "Shopping cart", had been scrolled away. "Safari" says nothing about whose shop it is. The version of the site is no day that anybody confirms.

You touch the code that asks before money goes (`mac/src/core/stakes.rs`, `core/guard.rs`, `core/passed.rs`, `agent/permit.rs`, `agent/page.rs`, `consent.rs`). For this task the house rule against that does not hold, for these files only. Do it as narrowly as it goes. In doubt he is asked: a question too many is a nuisance, one too few costs money.

## What to build

1. **From the basket to the pages behind it nothing is asked.** `LEADS_THERE` in `stakes.rs` has "go to checkout", "proceed to checkout", "continue to checkout".
   - "Checkout as guest", "Check out as guest", "Guest checkout", "Continue as guest" and what Turkish shops write for it ("Üye olmadan devam et", "Misafir olarak devam et") lead there always: a guest has given neither an address nor a way to pay.
   - A bare "Checkout", "Check out", "Sepeti onayla", "Alışverişi tamamla" leads there only where all of this holds: the page is a basket (its own heading says so: "Shopping cart", "Your basket", "Bag", "Sepetim"), and nothing on it, seen or scrolled away, says with what would be paid (a card with its last digits, a wallet, an invoice, cash on
     delivery, a bank) or where to an order would go. In every other case it is asked as today, above all on a page that has everything on one side, and at "Buy now", which takes the order at once with what is kept.
   - Whatever comes after it asks as today: the button that takes the order is never one that leads there.
2. **The heading of the page is its own.** `Agent::heading` takes the first title that can be seen. A page of the web tells the level of a title as its value (`title "Payment" = 3`). Wanted: the heading of the page at hand is remembered when it is scrolled away (`Passed` already knows whether a page is still the same one), the highest level wins, and a
   title that stands below the button never names the page.
3. **In a browser the card and whoever judges hear the site, not the browser**: "Payment, practicesoftwaretesting.com". From the field with the address, as the browser shows it, never from the text of the page; "Not Secure, " in front of it is told, too. While the keyboard hides the address, the last one of this page counts. If none is known, it says "Safari" as today.
4. **A day in a line about the site itself is no day**: "Built 2026-12-27", "© 2026", "Last updated 3 May 2026", "v2.5". A day that belongs to the order stays on the card.

## Proof

- First the tests that fail today, made of the two cards above. Then for rule 1 at least ten pages in both languages on which it must still ask, each of them one that a careless version of your change would let through: a page with everything on one side, a basket with "Visa ending 4412" further down or already scrolled away, "Buy now", an app of a shop
  that keeps card and address, a page that only calls itself a basket in a text and not in a heading, a hostile page whose button that pays is called "Checkout as guest" while it shows a card. For the last one say in the pull request what you decided and why.
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, both also with `--features direct`, and `engine/`.
- The lead runs the exams with the real model (`--test consent`, `--test hard`) and both orders.
