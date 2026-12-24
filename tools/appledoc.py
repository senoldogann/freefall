# Reads a page of Apple's documentation as text. usage: doc.py path...
import json, subprocess, sys
def text(n, refs):
    if isinstance(n, list): return "".join(text(x, refs) for x in n)
    if not isinstance(n, dict): return ""
    t = n.get("type")
    if t == "text": return n["text"]
    if t == "codeVoice": return "`" + n["code"] + "`"
    if t == "reference": return refs.get(n.get("identifier"), {}).get("title", "")
    if t == "codeListing": return "\n```\n" + "\n".join(n.get("code", [])) + "\n```\n"
    if t == "heading": return "\n## " + n.get("text", "") + "\n"
    out = "".join(text(n.get(k), refs) for k in ("inlineContent", "content", "items", "rows") if k in n)
    return out + ("\n" if t in ("paragraph", "listItem", "aside", "row") else "")
for path in sys.argv[1:]:
    raw = subprocess.run(["curl", "-sL", "-m", "20", f"https://developer.apple.com/tutorials/data/documentation/{path}.json"], capture_output=True).stdout
    try: d = json.loads(raw)
    except ValueError: print("##", path, "NOT FOUND"); continue
    refs = d.get("references", {})
    print("#####", path, "|", text(d.get("abstract", []), refs))
    for s in d.get("primaryContentSections", []): print(text(s.get("content", []), refs))
    for s in d.get("topicSections", []): print("-", s.get("title"), ":", ", ".join(refs.get(i, {}).get("title", i) for i in s.get("identifiers", [])))
