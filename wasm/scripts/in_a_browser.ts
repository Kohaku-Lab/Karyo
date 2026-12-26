/** Whether examples/page.html and PageStorage work: `node scripts/in_a_browser.ts BROWSER`, a Chrome or a Firefox. It opens no window. */
import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { basename, extname, join } from "node:path";

const HERE = new URL("../", import.meta.url);
const BROWSER = process.argv[2] ?? "chrome";
const KINDS: Record<string, string> = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
/** What each page says at the end. */
const PAGES = {
  "examples/page.html": "user: How is the fern?\nassistant: It is dry.",
  "tests/page_storage.html": "all is well",
};

/** Put into the page: it tells the server what it says, or what went wrong. */
const TELL = `<script>
  const tell = (body) => fetch("/told", { method: "POST", body });
  addEventListener("error", (event) => tell("error: " + event.message));
  addEventListener("unhandledrejection", (event) => tell("error: " + event.reason));
  addEventListener("DOMContentLoaded", () => {
    const said = document.querySelector("#said");
    const look = () => said.textContent && tell(said.textContent);
    new MutationObserver(look).observe(said, { childList: true });
    look();
  });
</script>`;

let resolve: (said: string) => void, reject: (why: unknown) => void;
const server = createServer(async (asked, answer) => {
  const path = new URL(asked.url ?? "/", "http://localhost").pathname;
  if (path === "/told") {
    const parts: Buffer[] = [];
    for await (const part of asked) parts.push(part as Buffer);
    answer.end();
    resolve(Buffer.concat(parts).toString());
    return;
  }
  try {
    const bytes = await readFile(new URL(`.${path}`, HERE));
    answer.writeHead(200, { "content-type": KINDS[extname(path)] ?? "text/plain" });
    answer.end(path.endsWith(".html") ? bytes.toString().replace("<pre", `${TELL}<pre`) : bytes);
  } catch {
    answer.writeHead(404).end();
  }
});
await new Promise<void>((begun) => server.listen(0, "127.0.0.1", begun));
for (const [page, expected] of Object.entries(PAGES)) {
  const told = new Promise<string>((done, failed) => ([resolve, reject] = [done, failed]));
  const profile = await mkdtemp(join(tmpdir(), "karyo-"));
  const address = `http://127.0.0.1:${(server.address() as AddressInfo).port}/${page}`;
  const words = /firefox/i.test(basename(BROWSER))
    ? ["--headless", "--no-remote", "--profile", profile, address]
    : ["--headless", "--disable-gpu", "--no-first-run", "--remote-debugging-port=0", `--user-data-dir=${profile}`, address];
  const browser = spawn(BROWSER, words, { stdio: "ignore" });
  const ended = new Promise<void>((done) => browser.once("exit", () => done()));
  browser.once("error", (why) => reject(why));
  const late = setTimeout(() => reject(new Error(`${page} has said nothing for a minute`)), 60_000);
  try {
    const said = await told;
    if (said !== expected) throw new Error(`${page} says\n${said}`);
    console.log(`${page} says what it should`);
  } finally {
    clearTimeout(late);
    if (browser.pid !== undefined && browser.kill()) await ended;
    await rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}
server.close();
server.closeAllConnections();
