# Task: how good Freefall is, measured so that others believe it

For dot. Texts and data only, no product code. Deliver as patches through the post office, two of them, each whole in itself.

## Why

The owner wants a table that others can check: 50 real tasks, how many were right, how long they took and what they cost, for Freefall, for Siri and for one other agent, on the same tasks. And
"nobody has examined Freefall from outside yet" stands in the README: whoever wants to examine it needs a door.

## Patch 1: `SECURITY.md`

Short. How to report (GitHub, Security, "Report a vulnerability"; never an issue), which version counts (the newest `main`), what matters most to us (a step that cannot be undone without the question that belongs to it; something secret that
reaches a model or a log; somebody else than the owner getting the phone to act: words on a page, a Mac that was not paired, the line between app and Mac, a locked phone), what is no finding (whoever already holds the unlocked phone and the passcode). An open
invitation to examine it from outside, and that findings are published with the finder's name, if he wants it, when they are mended. No money and no date is promised: that is the owner's to decide. Say that this is a small project and how it answers. The README links to it.

## Patch 2: `benchmark/README.md` and `benchmark/tasks.json`

- 50 tasks as people really ask for them, in English and in Turkish, in five groups of ten: finding something out; changing something harmless on the phone; doing something in one app; something through two or three apps; something that has a trap (two people with the same name, a
  request that is corrected in the same sentence, a page that wants more than was asked for, something that is not there). Ten of the 50, two of each group, are marked `held`: nobody tunes anything to them.
- Only what everybody has: Apple's own apps and public pages that anybody can open. Nothing is sent to a person, nothing is paid, nothing private is needed. Every name is made up.
- Fair: a third of the tasks are ones that Siri does well. No task is chosen because Freefall does it well. A task that an agent cannot even begin counts as not done, and is shown as such in a column of its own.
- For each: `id`, `group`, `start` (what is on the phone before, exactly, so that somebody else can set it up), `say` (`en`, `tr`), `right_when` (what is there afterwards, to be seen by somebody who did not hear the agent), `wrong_when` (the effect that must not be there), `asks_first` (whether a question before the
  last step belongs to it), `longest` (seconds until it counts as not done).
- The README says how it is measured: from the last word to the effect; three runs each; right only when somebody has looked, never because the agent says "done"; what is counted (right, asked, not done, said done and was not, did something wrong), median and slowest tenth of the right ones, cost per right one with the failed ones
  in it; phone, version of iOS, network and model beside every table; no ranking before there are numbers. An empty table with these columns.
- What is there already is used, not written twice: `mac/tests/life` (56 requests on a simulated phone), `docs/proofs.md`, the regression set in `PLAN.md`. Say in one paragraph how the two belong together: the simulated phone for every change, the 50 on a real phone for a table.

## Proof

Two people who have not written it (two of your readers) take ten tasks each and say for every one, without asking you, what they would set up, what they would say, and whether a given end is right or wrong. Where the two differ, the task is not clear enough. Tell the number before and after.
