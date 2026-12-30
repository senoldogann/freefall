"""usage: update-page.py <folder> <address> <link to the Mac> <version> <identifier of the app>: writes the page from which
an iPhone installs the Freefall-<version>.ipa in the folder, and serves it.

It is served to this Mac only (127.0.0.1:8794). `by-link.sh` has Tailscale bring it to the owner's own devices under `address`, with a
certificate, which iOS asks for before it installs anything (https://support.apple.com/guide/deployment/depce7cefc4d/web).
"""
import functools
import html
import plistlib
import sys
import urllib.parse
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PAGE = """<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="format-detection" content="telephone=no"><title>Freefall'ı güncelle</title>
<style>:root{{color-scheme:light dark}}body{{font:17px/1.45 -apple-system,system-ui;margin:0;padding:48px 24px;max-width:520px;background:light-dark(#fff,#0b0d10);color:light-dark(#0c1524,#f1f5f9)}}
h1{{font-size:28px;line-height:1.15;margin:0 0 12px}}p{{margin:0 0 16px;color:light-dark(#3f4c5c,#a3afbe)}}ol{{padding-left:22px}}li{{margin:8px 0}}
a{{display:block;text-align:center;font-weight:600;padding:16px;border-radius:14px;background:#c93a05;color:#fff;text-decoration:none;margin:28px 0}}</style>
<h1>Freefall'ı güncelle</h1><p>Sürüm {version}. Wi-Fi gerekmez. {size} MB indirir; üstüne kurarsan ayarların kalır, bu yüzden uygulamayı silme.</p><a href="{link}">Telefonuma yükle</a>
<ol><li>iOS sorunca <b>Yükle</b> de.</li><li>Ana ekranda simge dolana kadar bekle.</li><li>Freefall'ı bir kez aç. Uygulamayı silip kurduysan aşağıdaki düğmeye de bas.</li><li>Mobil verideysen uçak modunu birkaç saniye açıp kapat: güncelleme telefonun kendi kapısını kapatır, iOS da onu mobil veri açıkken yeniden açmaz.</li></ol><a href="{mac}">Mac'ime bağlan</a></html>
"""


class Handler(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".plist": "text/xml", ".ipa": "application/octet-stream", ".html": "text/html; charset=utf-8"}

    def end_headers(self) -> None:
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


def write(folder: Path, address: str, mac: str, version: str, app: str) -> None:
    package = {"assets": [{"kind": "software-package", "url": f"{address}/Freefall-{version}.ipa"}],
               "metadata": {"bundle-identifier": app, "bundle-version": version, "kind": "software", "title": "Freefall"}}
    (folder / "manifest.plist").write_bytes(plistlib.dumps({"items": [package]}))
    link = "itms-services://?action=download-manifest&amp;url=" + urllib.parse.quote(f"{address}/manifest.plist", safe="")
    (folder / "index.html").write_text(PAGE.format(size=round((folder / f"Freefall-{version}.ipa").stat().st_size / 1e6), version=version, link=link, mac=html.escape(mac, quote=True)))


if __name__ == "__main__":
    write(Path(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5])
    ThreadingHTTPServer(("127.0.0.1", 8794), functools.partial(Handler, directory=sys.argv[1])).serve_forever()
