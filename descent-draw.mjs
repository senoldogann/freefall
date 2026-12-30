// Draws three proposals for the timeline of a request, from the real times of one run of the benchmark (A06, browser phone, 2026-12-30).
// NODE_PATH=... PLAYWRIGHT_BROWSERS_PATH=... node draw.mjs <folder with the fonts> <folder for the pictures>
import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";

const { webkit } = createRequire(import.meta.url)("playwright");
const [fonts, out] = process.argv.slice(2);
const W = 440, H = 956;

const said = "22 Mart’ta Brackwell’den Highmarsh’a en ucuz iade edilebilir tren, iki kişi, yan yana, bir bisikletle.";
const result = "Rezervasyon NL-XRQGZ, 118,80 €";
const TOTAL = 26.6, THOUGHTS = 17, STEPS = 47;
// seconds since the last word, what happened, and what kind of moment it is
const moments = [
  [0.0, "Söyledin", "", "said"],
  [1.2, "Northline açıldı", "", "step"],
  [4.6, "Form dolduruldu", "gün, saat, iki yolcu, tek aktarma", "step"],
  [8.3, "40 bağlantı okundu", "en ucuz uygun: 07:16", "read"],
  [13.9, "Standard bilet seçildi", "24 saat öncesine kadar iade", "step"],
  [18.2, "Yan yana koltuk", "sessiz vagon 5, 1C ve 1D", "step"],
  [20.9, "Valiz ve bisiklet eklendi", "", "step"],
  [23.9, "Sana soruldu", "118,80 € ödeyeyim mi?", "asked"],
  [24.7, "Evet dedin, ödendi", "", "yes"],
  [26.6, "Bitti", result, "done"],
];
// where the time went: begin, end, what it was (thoughts are told by the log, the rest is work on the phone)
const thoughts = [[0.3, 1.1], [1.2, 2.4], [2.4, 3.6], [4.7, 5.7], [5.8, 6.7], [6.8, 7.8], [8.3, 10.4], [11.0, 12.0], [12.4, 13.8], [13.9, 14.9], [15.1, 16.0], [16.1, 18.0], [18.2, 19.3], [19.7, 20.7], [20.9, 21.9], [23.0, 23.8], [24.7, 26.6]];

const face = (name, file, weight) => `@font-face{font-family:"${name}";font-weight:${weight};src:url("file://${fonts}/${file}.ttf")}`;
const faces = ["Grotesk", "Cockpit", "Paper", "Soft", "Dots"].flatMap((name) => [["Regular", 400], ["SemiBold", 600], ["Bold", 700], ["Heavy", 800]].map(([cut, weight]) => face(name, `Freefall${name}-${cut}`, weight))).join("");
const seconds = (at) => at.toFixed(1).replace(".", ",");

function descent() {
  const top = 214, ground = 852, y = (at) => top + (at / TOTAL) * (ground - top);
  // the fall drifts from side to side; under the parachute it hangs still
  const x = (at) => 128 + 34 * Math.sin(at / 3.1) + 10 * Math.sin(at / 1.13);
  const path = Array.from({ length: 267 }, (_, i) => i / 10).map((at, i) => `${i ? "L" : "M"}${x(at).toFixed(1)} ${y(at).toFixed(1)}`).join("");
  const stars = Array.from({ length: 70 }, (_, i) => { const a = Math.sin(i * 91.7) * 43758.5, b = Math.sin(i * 47.3) * 12543.1, c = a - Math.floor(a), d = b - Math.floor(b); return `<circle cx="${(c * W).toFixed(1)}" cy="${(d * 430).toFixed(1)}" r="${(0.4 + 0.8 * ((i * 7) % 10) / 10).toFixed(2)}" fill="#fff" opacity="${(0.15 + 0.5 * (1 - d)).toFixed(2)}"/>`; }).join("");
  const asked = moments.find(([, , , kind]) => kind === "asked")[0];
  const canopy = (cx, cy) => `<g transform="translate(${cx} ${cy})"><path d="M-33 -36 A33 31 0 0 1 33 -36 Q22 -43 11 -36 Q0 -43 -11 -36 Q-22 -43 -33 -36Z" fill="#FF6A2B"/><path d="M-11 -36 Q-9 -62 0 -67 Q9 -62 11 -36" fill="#FFB08A" opacity=".75"/><path d="M-33 -36L0 0M-11 -36L0 0M11 -36L0 0M33 -36L0 0" stroke="#FFD9C7" stroke-width="1.1" fill="none"/></g>`;
  const room = ([, , more]) => (more ? 45 : 31);
  const places = moments.map(([at]) => y(at));
  for (let round = 0; round < 40; round++) for (let i = 1; i < places.length; i++) {
    const lack = places[i - 1] + room(moments[i - 1]) - places[i];
    if (lack > 0) { places[i - 1] -= lack * (i === 1 ? 0 : 0.5); places[i] += lack * (i === 1 ? 1 : 0.5); }
    if (i === places.length - 1) places[i] = Math.min(places[i], ground - 24);
  }
  const labels = moments.map(([at, what, more, kind], i) => {
    const at_y = places[i];
    const px = x(at), py = y(at), loud = kind === "asked" || kind === "done" || kind === "said";
    const dot = kind === "asked" ? canopy(px, py) + `<circle cx="${px}" cy="${py}" r="6" fill="#fff"/>` : kind === "done" ? `<circle cx="${px}" cy="${py}" r="11" fill="#fff"/><path d="M${px - 5} ${py}l3.6 4 6.6 -8" stroke="#D9480F" stroke-width="2.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/>` : `<circle cx="${px}" cy="${py}" r="${kind === "said" ? 6 : 4}" fill="#fff"/>`;
    return `${dot}<path d="M${px + 14} ${py}L${206} ${at_y}L214 ${at_y}" stroke="#fff" stroke-opacity=".28" fill="none"/>
      <text x="222" y="${at_y + 5}" class="t ${loud ? "loud" : ""}">${what}</text>${more ? `<text x="222" y="${at_y + 22}" class="m">${more.length > 34 ? more.slice(0, 33).trimEnd() + "…" : more}</text>` : ""}
      <text x="${40}" y="${py + 4}" class="s">${seconds(at)}</text>`;
  }).join("");
  return `<style>${faces}
    body{margin:0;width:${W}px;height:${H}px;overflow:hidden;background:linear-gradient(180deg,#040709 0%,#08171D 30%,#14424D 62%,#4d4a45 80%,#E2591C 97%,#FF7A36 100%);font-family:Grotesk;color:#fff;position:relative}
    h1{position:absolute;left:28px;right:28px;top:66px;margin:0;font-weight:600;font-size:21px;line-height:1.28;letter-spacing:-.01em}
    .top{position:absolute;left:28px;top:30px;font-weight:700;font-size:13px;letter-spacing:.02em;opacity:.7}
    .foot{position:absolute;left:28px;right:28px;bottom:30px;display:flex;justify-content:space-between;font-weight:600;font-size:14px}
    svg{position:absolute;inset:0}.t{font:600 15px Grotesk;fill:#fff;fill-opacity:.86}.loud{font-weight:800;font-size:17px;fill-opacity:1}.m{font:400 12.5px Grotesk;fill:#fff;fill-opacity:.66}.s{font:600 12px Cockpit;fill:#fff;fill-opacity:.6;text-anchor:end}
  </style><svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">${stars}<path d="${path}" stroke="#fff" stroke-opacity=".9" stroke-width="2" fill="none"/>
    ${thoughts.map(([a, b]) => `<path d="${Array.from({ length: 12 }, (_, i) => a + ((b - a) * i) / 11).map((at, i) => `${i ? "L" : "M"}${x(at).toFixed(1)} ${y(at).toFixed(1)}`).join("")}" stroke="#7FE3E6" stroke-width="5" stroke-linecap="round" fill="none" opacity=".55"/>`).join("")}
    <path d="M0 ${ground + 9} Q110 ${ground + 1} 220 ${ground + 8} T440 ${ground + 5} V${H} H0Z" fill="#2A0F06" opacity=".55"/>${labels}</svg>
  <div class="top">Freefall</div><h1>${said}</h1>
  <div class="foot"><span>${seconds(TOTAL)} saniye</span><span>${THOUGHTS} düşünce</span><span>${STEPS} adım</span><span>1 soru</span></div>`;
}

function record() {
  const top = 250, scale = 21.6;
  const rows = moments.map(([at, what, more, kind]) => ({ at, what, more, kind }));
  return `<style>${faces}
    body{margin:0;width:${W}px;height:${H}px;overflow:hidden;background:#0B0C0E;color:#F4F1EA;font-family:Cockpit;position:relative}
    .big{position:absolute;left:26px;top:58px;font-weight:800;font-size:92px;line-height:.9;letter-spacing:-.03em}.big small{font-size:26px;font-weight:600;letter-spacing:0;margin-left:8px;color:#9BA0A6}
    p{position:absolute;left:28px;right:28px;top:156px;margin:0;font-size:14.5px;line-height:1.38;color:#B9BDC2}
    .row{position:absolute;left:116px;right:22px}.row b{display:block;font-weight:600;font-size:15.5px;line-height:1.15}.row i{font-style:normal;display:block;color:#9BA0A6;font-size:12.5px;line-height:1.25;margin-top:2px}
    .at{position:absolute;left:0;width:62px;text-align:right;font-weight:600;font-size:12.5px;color:#9BA0A6}
    .asked b{color:#FFC24B}.done b{font-weight:800;font-size:18px;color:#7CF0B2}.yes b{color:#FFC24B}
  </style><div class="big">${seconds(TOTAL)}<small>saniye</small></div><p>${said}</p>
  <svg style="position:absolute;inset:0" width="${W}" height="${H}">
    <rect x="80" y="${top}" width="14" height="${TOTAL * scale}" rx="7" fill="#2A2D32"/>
    ${thoughts.map(([a, b]) => `<rect x="80" y="${top + a * scale}" width="14" height="${(b - a) * scale - 1.5}" rx="3" fill="#5B6470"/>`).join("")}
    ${rows.map(({ at, kind }) => `<circle cx="87" cy="${top + at * scale}" r="${kind === "done" || kind === "asked" ? 8 : 4.5}" fill="${{ asked: "#FFC24B", yes: "#FFC24B", done: "#7CF0B2" }[kind] ?? "#F4F1EA"}"/>`).join("")}
  </svg>
  ${(() => { let last = 0; return rows.map(({ at, what, more, kind }) => { const y = Math.max(top + at * scale - 9, last); last = y + (more ? (more.length > 44 ? 52 : 38) : 25); return `<div class="at" style="top:${top + at * scale - 8}px">${seconds(at)}</div><div class="row ${kind}" style="top:${y}px"><b>${what}</b>${more ? `<i>${more}</i>` : ""}</div>`; }).join(""); })()}
  <div style="position:absolute;left:28px;right:28px;bottom:26px;display:flex;justify-content:space-between;font-size:13px;color:#9BA0A6"><span><span style="display:inline-block;width:9px;height:9px;border-radius:2px;background:#5B6470;margin-right:6px"></span>${THOUGHTS} düşünce</span><span>${STEPS} adım</span><span>1 soru</span><span style="color:#F4F1EA;font-weight:600">Freefall</span></div>`;
}

function receipt() {
  // the bars are the run itself: each dark one is a thought, as wide as it was long
  const bars = thoughts.map(([a, b]) => `<rect x="${((a / TOTAL) * 296).toFixed(1)}" y="0" width="${(((b - a) / TOTAL) * 296).toFixed(1)}" height="58" fill="#1B1A17"/>`).join("");
  const teeth = Array.from({ length: 23 }, (_, i) => `L${i * 16 + 8} 9 L${(i + 1) * 16} 0`).join("");
  return `<style>${faces}
    body{margin:0;width:${W}px;height:${H}px;overflow:hidden;background:radial-gradient(120% 80% at 50% 0%,#D8D2C6,#B9B1A2);position:relative;font-family:Paper;color:#1B1A17}
    .paper{position:absolute;left:36px;width:368px;top:84px;height:788px;filter:drop-shadow(0 18px 26px rgba(60,48,28,.28))}
    .in{position:absolute;inset:0;padding:40px 36px 0}
    .brand{text-align:center;font-weight:800;font-size:27px;letter-spacing:-.01em}.sub{text-align:center;font:400 12.5px Cockpit;color:#6A655A;margin-top:5px}
    .said{margin:20px 0 14px;font-size:17px;line-height:1.36;font-style:normal}
    .l{display:flex;gap:12px;align-items:baseline;font:400 13.5px Cockpit;padding:5.5px 0}.l span:first-child{flex:1}.l em{font-style:normal;color:#6A655A;display:block;font-size:11.8px;margin-top:2px}.l time{font-weight:600}
    .cut{border-top:1.5px dashed #A79F8E;margin:9px 0}.sum{display:flex;justify-content:space-between;align-items:baseline;font-weight:800;font-size:28px;margin:12px 0 2px}.n{font:400 13px Cockpit;color:#6A655A;display:flex;justify-content:space-between}
    .res{font-size:18px;font-weight:700;margin:16px 0 14px}
  </style><div class="paper"><svg width="368" height="788" style="position:absolute"><path d="M0 0${teeth}V788${Array.from({ length: 23 }, (_, i) => `L${368 - i * 16 - 8} 779 L${368 - (i + 1) * 16} 788`).join("")}Z" fill="#FBF8F0"/></svg><div class="in">
    <div class="brand">Freefall</div><div class="sub">30 Aralık 2026, 16:59</div><div class="said">${said}</div><div class="cut"></div>
    ${moments.slice(1, -1).map(([at, what, more], i, all) => `<div class="l"><span>${what}${more ? `<em>${more}</em>` : ""}</span><time>${seconds(at)}</time></div>`).join("")}
    <div class="cut"></div><div class="res">${result}</div><div class="sum"><span>Toplam</span><span>${seconds(TOTAL)} sn</span></div>
    <div class="n"><span>${THOUGHTS} düşünce</span><span>${STEPS} adım</span><span>1 soru</span></div>
    <svg width="296" height="58" style="margin-top:18px">${bars}</svg></div></div>`;
}

const browser = await webkit.launch();
const page = await (await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: 2 })).newPage();
for (const [name, html] of Object.entries({ "a-dusus": descent(), "b-kayit": record(), "c-fis": receipt() })) {
  const file = `${out}/${name}.html`;
  writeFileSync(file, `<!doctype html><meta charset="utf-8">${html}`);
  await page.goto(`file://${file}`);
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: `${out}/${name}.png` });
}
await browser.close();
