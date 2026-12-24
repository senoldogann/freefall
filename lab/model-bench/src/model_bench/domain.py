"""Typed data and pure functions: screens, cases, prompts, parsing and scoring."""

import re
from typing import Literal

from pydantic import BaseModel, ConfigDict

_RULES = """Pick the item that leads to the goal fastest, even if it only opens the right section. \
Something named on the screen is always tapped, never launched. If the goal is not on this screen but may be \
further down, scroll. If the task belongs to a different app, launch that app. If a welcome or permission \
sheet covers the app, deal with it first. If the answer is already readable on the screen, finish with it. \
Labels may be in another language than the task."""

SYSTEM_PROMPT = f"""You operate an iPhone for its owner. You see one screen as a numbered list.
Reply with the next action only, one line, no explanation:
tap N              tap item N
type N "text"      focus the text box N and type; only for items called field or search
scroll down        show more of this screen (or: scroll up)
launch "App"       switch to a different app
done "answer"      the task is finished, or the answer is on screen

{_RULES}

Examples for a screen with: 1 button "Back", 2 row "Order 12, Delivered", 3 button "Add", 4 search "Search"
Task: Yeni sipariş oluştur -> tap 3
Task: Önceki sayfaya dön -> tap 1
Task: kahve siparişimi ara -> type 4 "kahve"
Task: Sipariş 12 geldi mi? -> done "Evet, teslim edildi"
Task: Müzik çal -> launch "Music" """.rstrip()

SYSTEM_PROMPT_JSON = f"""You operate an iPhone for its owner. You see one screen as a numbered list.
Choose the next action only. Answer as JSON with these keys:
do: "tap" (item n), "type" (write text into item n; only for items called field or search), \
"scroll" (show more; text is "down" or "up"), "launch" (switch to the different app named in text), \
"done" (finished, or the answer is on screen; text is the answer)
n: the item number, or 0 when no item is used
text: the text, or "" when none is needed

{_RULES}

Examples for a screen with: 1 button "Back", 2 row "Order 12, Delivered", 3 button "Add", 4 search "Search"
Task: Yeni sipariş oluştur -> {{"do":"tap","n":3,"text":""}}
Task: Önceki sayfaya dön -> {{"do":"tap","n":1,"text":""}}
Task: kahve siparişimi ara -> {{"do":"type","n":4,"text":"kahve"}}
Task: Sipariş 12 geldi mi? -> {{"do":"done","n":0,"text":"Evet, teslim edildi"}}
Task: Müzik çal -> {{"do":"launch","n":0,"text":"Music"}}"""


class Frozen(BaseModel):
    model_config = ConfigDict(frozen=True, extra="ignore")


class ScreenItem(Frozen):
    index: int
    role: str
    label: str
    value: str


class ScreenBody(Frozen):
    app: str
    items: tuple[ScreenItem, ...]


class Screen(Frozen):
    name: str
    language: str
    nodes: int
    text: str
    screen: ScreenBody


class Accept(Frozen):
    """One acceptable action. `label` is a regular expression matched against item labels."""

    verb: Literal["tap", "type", "scroll", "launch", "done"]
    label: str = ""
    text: str = ""


class Case(Frozen):
    id: str
    screen: str
    language: str
    task: str
    history: tuple[str, ...] = ()
    accept: tuple[Accept, ...]


class Action(Frozen):
    verb: Literal["tap", "type", "scroll", "launch", "done", "invalid"]
    index: int = 0
    text: str = ""


class JsonAction(Frozen):
    """The shape a small model is forced into by constrained decoding."""

    do: Literal["tap", "type", "scroll", "launch", "done"]
    n: int
    text: str


class Completion(Frozen):
    text: str
    first_token_ms: float
    total_ms: float
    prompt_tokens: int
    output_tokens: int


class Outcome(Frozen):
    model: str
    case_id: str
    reply: str
    correct: bool
    valid: bool
    completion: Completion


_LINE = re.compile(
    r"^\W*(?:(?P<tap>tap)\s+#?(?P<tap_n>\d+)|(?P<type>type)\s+#?(?P<type_n>\d+)\s+[\"“'](?P<type_text>.*?)[\"”']"
    r"|(?P<scroll>scroll)\s+(?P<direction>up|down)|(?P<launch>launch|open)\s+[\"“']?(?P<app>[^\"”']+)[\"”']?"
    r"|(?P<done>done)\b\s*[\"“']?(?P<answer>.*?)[\"”']?\s*$)",
    re.IGNORECASE,
)


def user_prompt(case: Case, screen: Screen) -> str:
    history = "\n".join(case.history) if case.history else "none"
    return f"Task: {case.task}\nDone so far: {history}\nScreen: {screen.text}\nNext action:"


def parse_action(reply: str) -> Action:
    without_thinking = re.sub(r"<think>.*?</think>", "", reply, flags=re.DOTALL)
    for line in without_thinking.splitlines():
        match = _LINE.match(line.strip().strip("`*"))
        if match is None:
            continue
        if match["tap"]:
            return Action(verb="tap", index=int(match["tap_n"]))
        if match["type"]:
            return Action(verb="type", index=int(match["type_n"]), text=match["type_text"])
        if match["scroll"]:
            return Action(verb="scroll", text=match["direction"].lower())
        if match["launch"]:
            return Action(verb="launch", text=match["app"].strip())
        return Action(verb="done", text=(match["answer"] or "").strip())
    return Action(verb="invalid")


def as_line(action: JsonAction) -> str:
    match action.do:
        case "tap":
            return f"tap {action.n}"
        case "type":
            return f'type {action.n} "{action.text}"'
        case "scroll":
            return f"scroll {action.text or 'down'}"
        case "launch":
            return f'launch "{action.text}"'
        case "done":
            return f'done "{action.text}"'


def _label_of(screen: Screen, index: int) -> str | None:
    return next((item.label for item in screen.screen.items if item.index == index), None)


def repaired(action: Action, screen: Screen) -> Action:
    """Launching something that is a label on this screen can only mean tapping it."""
    if action.verb != "launch":
        return action
    wanted = action.text.casefold()
    on_screen = next((item.index for item in screen.screen.items if item.label.casefold() == wanted), None)
    return action if on_screen is None else Action(verb="tap", index=on_screen)


def is_accepted(action: Action, accept: Accept, screen: Screen) -> bool:
    if action.verb != accept.verb:
        return False
    if action.verb in ("tap", "type"):
        label = _label_of(screen, action.index)
        if label is None or re.search(accept.label, label, re.IGNORECASE) is None:
            return False
    return accept.text == "" or re.search(accept.text, action.text, re.IGNORECASE) is not None


def score(model: str, case: Case, screen: Screen, completion: Completion) -> Outcome:
    action = repaired(parse_action(completion.text), screen)
    return Outcome(
        model=model,
        case_id=case.id,
        reply=completion.text.strip()[:120],
        correct=any(is_accepted(action, accept, screen) for accept in case.accept),
        valid=action.verb != "invalid",
        completion=completion,
    )


def unreachable_targets(case: Case, screen: Screen) -> tuple[Accept, ...]:
    """Expectations that no item on the screen can satisfy, so a typo cannot pass as a model failure."""
    return tuple(
        accept
        for accept in case.accept
        if accept.verb in ("tap", "type")
        and not any(re.search(accept.label, item.label, re.IGNORECASE) for item in screen.screen.items)
    )
