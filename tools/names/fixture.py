"""heard.tsv and clips.tsv become the file the test of `PersonFinder` reads: country, voice, name in the contacts, readings of the whole sentence."""
import pathlib, sys

HERE = pathlib.Path(__file__).parent
heard = dict(line.split("\t", 1) for line in (HERE / "heard.tsv").read_text().splitlines())
lines = []
for row in (HERE / "clips.tsv").read_text().splitlines():
    clip, country, voice, latin, local = row.split("\t")
    pieces = [piece.split("|") for piece in heard[clip].split(";")]
    # what came with no sureness at all was only on its way
    pieces = [readings for sure, *readings in pieces if float(sure) > 0]
    count = max((len(readings) for readings in pieces), default=0)
    sentences = []
    for rank in range(count):
        sentence = " ".join("".join(readings[min(rank, len(readings) - 1)] for readings in pieces).split())
        if sentence not in sentences:
            sentences.append(sentence)
    lines.append("\t".join([country, voice, local, "|".join(sentences[:6])]))
pathlib.Path(sys.argv[1]).write_text("\n".join(lines) + "\n")
print(len(lines))
