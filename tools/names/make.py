"""Names from a public list, said by a voice of their own language and by a Turkish one, each in the middle of a Turkish request."""
import csv, pathlib, subprocess, wave
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).parent
OUT = HERE / "clips"
RATE = 16000
VOICES = {"FI": "Satu", "RU": "Milena", "DE": "Anna", "US": "Samantha", "FR": "Thomas", "ES": "Mónica", "SE": "Alva", "PL": "Zosia", "UA": "Lesya", "IT": "Alice", "EG": "Majed", "TR": "Yelda"}
TURKISH = "Yelda (Enhanced)"


def say(voice: str, text: str, path: pathlib.Path) -> bytes:
    subprocess.run(["say", "-v", voice, "-o", str(path), f"--data-format=LEI16@{RATE}", text], check=True, capture_output=True)
    with wave.open(str(path)) as sound:
        return sound.readframes(sound.getnframes())


def trimmed(sound: bytes) -> bytes:
    """Without the silence around it."""
    samples = memoryview(sound).cast("h")
    loud = [at for at in range(0, len(samples), 80) if max(map(abs, samples[at:at + 80]), default=0) > 250]
    return bytes(samples[loud[0]:loud[-1] + 80]) if loud else b""


def write(path: pathlib.Path, sound: bytes) -> None:
    silence = b"\0\0" * (RATE // 5)
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1), out.setsampwidth(2), out.setframerate(RATE)
        out.writeframes(silence + sound + silence)


def names() -> list[tuple[str, int, str, str]]:
    rows = list(csv.DictReader(open(HERE / "data/forenames.csv", encoding="utf-8-sig")))
    found = []
    for country in VOICES:
        seen = {}
        for row in (row for row in rows if row["Country"] == country):
            local, latin = row["Localized Name"].strip(), row["Romanized Name"].strip() or row["Localized Name"].strip()
            if local and " " not in local:
                seen.setdefault(latin, local)
        found += [(country, at, latin, local) for at, (latin, local) in enumerate(list(seen.items())[:24])]
    return found


def make(case: tuple[str, int, str, str]) -> str:
    country, at, latin, local = case
    lines = []
    for how, voice, text in [("own", VOICES[country], local), ("turkish", TURKISH, latin)]:
        stem = f"{country}-{at:02d}-{how}"
        name = trimmed(say(voice, text, OUT / f"{stem}.part.wav"))
        (OUT / f"{stem}.part.wav").unlink()
        write(OUT / f"{stem}.wav", name + REST)
        lines.append("\t".join([f"{stem}.wav", country, how, latin, local]))
    return "\n".join(lines)


OUT.mkdir(exist_ok=True)
REST = trimmed(say(TURKISH, "yı ara", OUT / "rest.part.wav"))
(OUT / "rest.part.wav").unlink()
with ThreadPoolExecutor(6) as pool:
    lines = list(pool.map(make, names()))
(HERE / "clips.tsv").write_text("\n".join(lines) + "\n")
print(len(lines), "names")
