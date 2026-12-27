# A lighter simulator (2026-12-27)

What another agent found and handed over at the owner's wish. Nothing of it is measured here yet.

- SimSlim (github.com/MobAI-App/simslim, ae5ad00) switches off services of a simulator by a profile. Built on this Mac (M4, 16 GB, Xcode 27.3, iOS 27.2);
  its six source tests and an offline check of a profile passed. 4.0 to 0.9 GB is the authors' own number, for their empty simulator.
- Its usual profile takes 173 services, speech and Live Activities among them, which Freefall needs. First profile to try, 25 services of family, health and mdm:
  `{"name":"Freefall simulator trial","except":["widgets","siri","search","icloud","store","pim","web","photos","apps","messaging","connectivity","telemetry","other"]}`.
  Its `doctor` was asked offline for siri, widgets, spotlight, push, contacts, reminders, calendar, maps, weather, universal-links, keychain-sync and app-store.
- The device tools of T3 did not find the trial simulator twice, although Xcode did. To be looked at again.

How it is to be done:

1. One command for all projects, of a fixed version and removable, kept with the owner's tools. The profile and the abilities it must keep lie in the project. Without a
   profile the simulator stays as it is. No fixed paths, device ids or caches.
2. A simulator of its own for each job, made by the command and removed by it, also after a failure or a stop. Simulators that exist are not touched, nor the owner's iPhone.
3. The same model and iOS with and without the profile, at rest after the same wait and under the same tests (`ios/Tests`): memory, processes, memory pressure and swap of the Mac, time
   to start and time of the tests, building apart. One simulator first, then two at once. The same tests have to pass, and what fails or is skipped is named.
4. GitHub's checks only if it is faster there with its installation counted.
5. Shown at the end: the command in a new project, how to undo it, the gain on this Mac, and how many simulators it carries.
