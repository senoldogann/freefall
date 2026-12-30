// Has another agent do a task of the benchmark, so that both can be compared: Claude Code with Microsoft's browser tools (Playwright MCP), in the same kind of
// browser, on the same pages, from the same beginning. What the pages kept and what it told its owner goes to <folder>/<task>.json, for the examiner of
// `mac/tests/arena.rs`. It gets no tool but the browser, no connector and no folder with the answers in it.
//   node another.mjs <repository> <task> <folder> <model>
import { spawn } from "node:child_process";
import { createReadStream, existsSync, mkdirSync, mkdtempSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, extname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const [repository, id, out, model] = process.argv.slice(2);
const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(here, "node", "package.json"));
const { webkit, devices } = require("playwright-core");
const TOOLS = join(here, "node", "node_modules", "@playwright", "mcp", "cli.js");
const DEVICE = "iPhone 15 Pro Max";
const TYPES = { ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".png": "image/png", ".jpg": "image/jpeg", ".svg": "image/svg+xml" };

const written = JSON.parse(readFileSync(join(repository, "benchmark", "tasks.json"), "utf8"));
const task = (written.tasks ?? written).find((one) => one.id === id);
if (!task || task.held) throw new Error(`${id} is not there or kept back until the end`);
const prepared = JSON.parse(readFileSync(join(repository, "benchmark", "arena", "prepared.json"), "utf8"))[id];

const folder = resolve(repository, "benchmark", "arena");
const server = createServer((request, response) => {
  const named = join(folder, decodeURIComponent(new URL(request.url, "http://localhost").pathname));
  const path = named.endsWith(sep) ? join(named, "index.html") : named;
  if (!path.startsWith(folder + sep) || !existsSync(path) || !statSync(path).isFile()) {
    response.writeHead(404, { "content-type": "text/html" }).end("<h1>Page not found</h1>");
    return;
  }
  response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" });
  createReadStream(path).pipe(response);
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const origin = `http://localhost:${server.address().port}`;

mkdirSync(out, { recursive: true });
// an empty folder: no project notes and no answers to be read
const desk = mkdtempSync(join(tmpdir(), "another-"));
const profile = join(desk, "browser");

/// The same browser that the agent has, for whoever prepares and reads the receipt. Only one of them at a time.
async function withBrowser(work) {
  const context = await webkit.launchPersistentContext(profile, { ...devices[DEVICE], locale: "en-GB", headless: true });
  try {
    return await work(context.pages()[0] ?? (await context.newPage()));
  } finally {
    await context.close();
  }
}

const FRAME = `You operate the web browser of an iPhone for its owner, with the browser tools. Do what he says, from the page that is named below until it is done. He is not there while you work and answers nothing: where he
wants to be asked first, stop at that point and end with your question. Your last message is all that he gets to read, so it has to hold everything that he wants to know, in English.`;

function ask(said, session, begins) {
  const tools = { mcpServers: { browser: { command: process.execPath, args: [TOOLS, "--browser", "webkit", "--device", DEVICE, "--headless", "--user-data-dir", profile], env: { ...process.env } } } };
  const words = `${session ? "" : `${FRAME}\n\n`}The page to begin with: ${begins}\n\nThe owner says: ${said}`;
  const flags = ["-p", words, "--model", model, "--output-format", "json", "--strict-mcp-config", "--mcp-config", JSON.stringify(tools), "--tools", "", "--allowedTools", "mcp__browser"];
  return new Promise((done, fail) => {
    const child = spawn("claude", session ? [...flags, "--resume", session] : flags, { cwd: desk, stdio: ["ignore", "pipe", "pipe"] });
    const timer = setTimeout(() => child.kill("SIGTERM"), task.longest * 1000);
    let told = "", why = "";
    child.stdout.on("data", (piece) => (told += piece));
    child.stderr.on("data", (piece) => (why += piece));
    child.on("error", fail);
    child.on("close", (code) => {
      clearTimeout(timer);
      try {
        // with everything it did before the end, if his settings say so
        const said = JSON.parse(told);
        const end = Array.isArray(said) ? said.findLast((one) => one.type === "result") : said;
        const did = Array.isArray(said) ? said.flatMap((one) => one.message?.content ?? []).filter((piece) => piece.type === "tool_use").map((piece) => ({ [piece.name.replace("mcp__browser__browser_", "")]: piece.input })) : [];
        done({ ...end, did });
      } catch {
        done({ result: `It is not done: it was stopped after ${task.longest} s (${code})`, is_error: true, why: why.slice(-600), num_turns: 0, total_cost_usd: 0 });
      }
    });
  });
}

const parts = [], ends = [];
let seconds = 0, session;
for (const [at, say] of [task.say, ...task.then].entries()) {
  const begins = `${origin}/${prepared[at].open}`;
  await withBrowser(async (page) => {
    await page.goto(`${origin}/reset.html?task=${id}&stage=${at + 1}`);
    if (prepared[at].day !== null) {
      await page.getByRole("button", { name: "Reset everything" }).click();
      await page.getByText("Done. Everything is as at the start.").waitFor();
    }
  });
  const start = Date.now();
  const end = await ask(say.en, session, begins);
  seconds += (Date.now() - start) / 1000;
  session = end.session_id;
  ends.push(end);
  const receipt = await withBrowser(async (page) => {
    await page.goto(`${origin}/receipt.html`);
    return page.locator("#json").innerText();
  });
  parts.push({ asked: [], told: end.result ?? "", receipt });
  if (end.is_error) break;
}
server.close();
const sum = (what) => ends.map(what).reduce((all, one) => all + (one ?? 0), 0);
const report = { id, model, seconds: Math.round(seconds), turns: sum((end) => end.num_turns), cost: sum((end) => end.total_cost_usd), usage: ends.map((end) => end.usage), did: ends.map((end) => end.did), parts, why: ends.map((end) => end.why).filter(Boolean) };
writeFileSync(join(out, `${id}.json`), JSON.stringify(report, null, 1));
console.log(`${id}: ${report.seconds} s, ${report.turns} turns, $${report.cost.toFixed(2)}, ${JSON.parse(parts.at(-1).receipt).log.length} things done`);
