# Freefall

A voice agent that operates one iPhone, in Turkish: say what you want, and it is done.

It is its owner's own program for his own phone, signed with his own certificate. It is not an App Store app, there is no
version to download, and it is not made for other people's phones.

- **Fast where nothing has to be thought about.** Alarms, reminders, settings, sums and everything that was done once before run
  without a model. Claude is asked for the rest and writes the whole way at once.
- **It presses controls by their names**, through the accessibility interfaces of iOS that Apple's own tools for developers use,
  not by places on a picture.
- **What cannot be undone is asked about.** A second, separate Claude judges such steps, code writes the question, and a book of
  every job is there so that nothing is done twice.
- **What it reads goes to a model.** For whatever needs thinking, his words and the text of the pages it works on, sometimes a picture of the screen, go to
  Anthropic or to the provider he chose. Password fields, card numbers, codes and API keys are cut out before that where rules recognise them. All of it stands in
  [docs/architecture.md](docs/architecture.md#what-leaves-the-two-devices).

How it works stands in [docs/architecture.md](docs/architecture.md), what is planned and what was proved in [PLAN.md](PLAN.md), the
sources behind the decisions in `research_notes/`, and the commands to build and test it in [AGENTS.md](AGENTS.md).

## Before you try any of it

It drives a phone through interfaces for developers, unlocks it and presses buttons. Nobody has examined it from outside. If you find a
hole, please report it privately with "Report a vulnerability" under Security, not in an issue.

Not affiliated with or endorsed by Apple, Anthropic or OpenAI, and not related to other projects of the same name.

## Licence

[MIT](LICENSE). Whose work is used, and under which licence, is in [NOTICE.md](NOTICE.md).
