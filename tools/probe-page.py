"""Writes the page from which the owner puts the trial app on the phone. usage: probe-page.py <folder> <address of the page>"""

import plistlib
import sys
import urllib.parse
from pathlib import Path

PAGE = """<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Freefall hücresel deneme</title>
<style>:root{{color-scheme:light dark}}body{{font:17px/1.5 -apple-system,system-ui;margin:0;padding:40px 24px;max-width:520px;background:light-dark(#fff,#0b0d10);color:light-dark(#0c1524,#f1f5f9)}}
h1{{font-size:28px;line-height:1.15;margin:0 0 12px}}p{{margin:0 0 16px}}ol{{padding-left:22px}}li{{margin:10px 0}}
a{{display:block;text-align:center;font-weight:600;padding:16px;border-radius:12px;background:#c93a05;color:#fff;text-decoration:none;margin:24px 0}}</style>
<h1>Hücresel deneme</h1><p>Ayrı, küçük bir uygulama ({size} MB). Freefall'ın kendisi değişmez.</p>
<a href="{link}">Telefonuma yükle</a>
<ol><li>Wi-Fi kapalıyken <b>Freefall Deneme</b>'yi aç ve <b>Başla</b>'ya dokun.</li><li>VPN iznini ver. Tailscale bu sırada kapanır.</li><li>Ekrandaki adımları izle, sonunda <b>Bitir</b>'e dokun.</li><li>Tailscale'i yeniden aç ve sonucu gönder.</li></ol></html>
"""


def write(folder: Path, address: str) -> None:
    package = {
        "assets": [{"kind": "software-package", "url": f"{address}/Probe.ipa"}],
        "metadata": {"bundle-identifier": "dev.freefall.probe", "bundle-version": "1.0", "kind": "software", "title": "Freefall Deneme"},
    }
    (folder / "manifest.plist").write_bytes(plistlib.dumps({"items": [package]}))
    link = "itms-services://?action=download-manifest&amp;url=" + urllib.parse.quote(f"{address}/manifest.plist", safe="")
    size = round((folder / "Probe.ipa").stat().st_size / 1e6, 1)
    (folder / "index.html").write_text(PAGE.format(size=f"{size}".replace(".", ","), link=link))


if __name__ == "__main__":
    write(Path(sys.argv[1]), sys.argv[2])
