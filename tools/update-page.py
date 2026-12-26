"""usage: update-page.py <folder> <address>: writes index.html and manifest.plist for OTA install + 5G Shortcut.

Files are served by `freefall serve` (`mac/src/funnel.rs`) under `/u/<token>/*` on 127.0.0.1:8794 behind Tailscale Funnel
(`https://<host>:8443`), so updates work on 5G whether Tailscale VPN is on or off, while unauthenticated paths return 404.
"""
import plistlib
import sys
import urllib.parse
from pathlib import Path

PAGE = """<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Freefall'ı güncelle</title>
<style>:root{{color-scheme:light dark}}body{{font:17px/1.45 -apple-system,system-ui;margin:0;padding:40px 24px;max-width:520px;background:light-dark(#fff,#0b0d10);color:light-dark(#0c1524,#f1f5f9)}}
h1{{font-size:28px;line-height:1.15;margin:0 0 12px}}p{{margin:0 0 16px;color:light-dark(#3f4c5c,#a3afbe)}}ol{{padding-left:22px}}li{{margin:8px 0}}
a.btn{{display:block;text-align:center;font-weight:600;padding:16px;border-radius:14px;background:#c93a05;color:#fff;text-decoration:none;margin:20px 0}}
a.sec{{display:block;text-align:center;font-weight:600;padding:15px;border-radius:14px;background:light-dark(#eef1f5,#1c2128);color:light-dark(#0c1524,#f1f5f9);text-decoration:none;margin:14px 0}}</style>
<h1>Freefall'ı güncelle</h1><p>Wi-Fi gerekmez. {size} MB indirir; ayarların ve hafızan kalır.</p>
<a class="btn" href="{link}">1. Telefonuma yükle</a>
<a class="sec" href="{shortcut}">2. Freefall 5G kestirmesini ekle</a>
<ol><li>Önce <b>Telefonuma yükle</b> de, simge dolunca Freefall'ı bir kez aç (yerel anahtarı Mac'ten otomatik alır).</li>
<li>Ardından <b>Freefall 5G kestirmesini ekle</b> de.</li>
<li>5G'de ilk kez açarken bu kestirmeyi çalıştır (veya Arkaya Dokun'a ata): yerel tüneli açıp tüm ekran kontrolünü 5G'de ~20 ms hızla etkinleştirir.</li></ol></html>
"""


def write(folder: Path, address: str) -> None:
    package = {
        "assets": [{"kind": "software-package", "url": f"{address}/Freefall.ipa"}],
        "metadata": {
            "bundle-identifier": "dev.freefall.app",
            "bundle-version": "1.0",
            "kind": "software",
            "title": "Freefall",
        },
    }
    (folder / "manifest.plist").write_bytes(plistlib.dumps({"items": [package]}))
    link = "itms-services://?action=download-manifest&amp;url=" + urllib.parse.quote(f"{address}/manifest.plist", safe="")
    shortcut = f"{address}/Freefall5G.shortcut"
    (folder / "index.html").write_text(PAGE.format(size=round((folder / "Freefall.ipa").stat().st_size / 1e6), link=link, shortcut=shortcut))


if __name__ == "__main__":
    write(Path(sys.argv[1]), sys.argv[2])
