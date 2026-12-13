// The runtime proof of ADR-0009 D1 and D2: a real browser, the real binary, the
// real policy, and a refusal to pass on anything the page logged.
//
// Three things are asserted, and the third is the one that matters:
//
//   1. the console renders under the policy — if `script-src 'self'` were
//      incompatible with the bundle, nothing would appear at all;
//   2. the browser reports no CSP violation and no page error — a static gate
//      cannot see a violation raised by a dependency at runtime;
//   3. markup typed into the search box stays text — the console echoes the
//      filter back on purpose (`#echo`), so this is the one place where an
//      injection would show up as an element instead of a string.
//
// Run: node web/e2e/console.mjs  (expects a server already listening, or set
// DELONIX_UI_E2E_SPAWN=path/to/delonix-ui to have it started here)

import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const PORT = process.env.DELONIX_UI_E2E_PORT ?? "8761";
const BASE = `http://127.0.0.1:${PORT}`;
const INJECTION = `<img src=x onerror="window.__xss=1">`;

const failures = [];
function check(condition, what) {
  if (condition) {
    console.log(`  ok   ${what}`);
  } else {
    failures.push(what);
    console.log(`  FAIL ${what}`);
  }
}

async function waitForServer() {
  for (let i = 0; i < 100; i += 1) {
    try {
      const response = await fetch(`${BASE}/healthz`);
      if (response.ok) return;
    } catch {
      // not listening yet
    }
    await sleep(100);
  }
  throw new Error(`no server on ${BASE} after 10s`);
}

let server;
if (process.env.DELONIX_UI_E2E_SPAWN) {
  server = spawn(process.env.DELONIX_UI_E2E_SPAWN, ["--serve"], {
    env: { ...process.env, DELONIX_UI_LISTEN: `127.0.0.1:${PORT}` },
    stdio: ["ignore", "inherit", "inherit"],
  });
}

try {
  await waitForServer();

  const browser = await chromium.launch();
  const page = await browser.newPage();

  // Everything the browser complains about, kept. A CSP violation arrives as a
  // console error, and a test that ignores console output cannot see it.
  const violations = [];
  const errors = [];
  page.on("console", (message) => {
    const text = message.text();
    if (/Content Security Policy|Refused to/i.test(text)) violations.push(text);
    else if (message.type() === "error") errors.push(text);
  });
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("requestfailed", (request) => errors.push(`request failed: ${request.url()}`));

  const response = await page.goto(BASE, { waitUntil: "networkidle" });

  console.log("the policy the browser was given");
  check(response.status() === 200, `GET / is 200 (got ${response.status()})`);
  const csp = response.headers()["content-security-policy"] ?? "";
  check(csp.includes("default-src 'none'"), "default-src 'none' is in force");
  check(csp.includes("script-src 'self'"), "script-src 'self' is in force");
  check(!csp.includes("unsafe-inline"), "no 'unsafe-inline'");
  check(!csp.includes("unsafe-eval"), "no 'unsafe-eval'");

  console.log("the console under that policy");
  await page.waitForFunction(() => window.__consoleReady === true, null, { timeout: 10_000 });
  const groups = await page.locator("nav a, nav button").count();
  check(groups >= 8, `the eight sidebar groups rendered (found ${groups})`);
  check(
    (await page.locator("#env").innerText()).length > 0,
    "the environment pill says something rather than nothing",
  );

  console.log("the injection stays text");
  const search = page.locator('input[type="search"], input[name="search"], input').first();
  await search.fill(INJECTION);
  await page.waitForTimeout(200);
  const echo = page.locator("#echo");
  check((await echo.innerText()).includes(INJECTION), "the filter is echoed back verbatim");
  check((await echo.locator("img").count()) === 0, "no element was created from the typed markup");
  check((await page.evaluate(() => window.__xss)) === undefined, "the handler never ran");

  console.log("what the browser reported");
  for (const violation of violations) console.log(`  violation: ${violation}`);
  for (const error of errors) console.log(`  error: ${error}`);
  check(violations.length === 0, "zero CSP violations");
  check(errors.length === 0, "zero page errors and zero failed requests");

  await browser.close();
} finally {
  server?.kill();
}

if (failures.length > 0) {
  console.error(`\nconsole e2e: ${failures.length} failure(s)`);
  process.exit(1);
}
console.log("\nconsole e2e: all checks passed");
