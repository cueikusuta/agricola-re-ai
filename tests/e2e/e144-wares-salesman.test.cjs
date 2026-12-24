"use strict";

const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

async function postFrom(page, endpoint, browserInput) {
  const pending = page.waitForResponse(response =>
    new URL(response.url()).pathname === endpoint && response.request().method() === "POST");
  await browserInput();
  const response = await pending;
  assert.equal(response.ok(), true, await response.text());
  const state = await response.json();
  await page.waitForFunction(() => !busy);
  return state;
}

function load(page, save) {
  return postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "e144-synthetic.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  }));
}

test("E144: choose a resource in Chromium and restore the recorded reward", async t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "agricola-e144-e2e-"));
  t.after(() => fs.rmSync(dir, {recursive: true, force: true}));
  const fixture = path.join(dir, "save.json");
  execFileSync("cargo", [
    // e144_wares_salesman_choice is a standalone [[test]] target (build.rs
    // STANDALONE_TESTS), so the bundle targets never contain this fixture.
    "test", "--locked", "--test", "e144_wares_salesman_choice",
    "generate_e144_browser_fixture", "--", "--ignored", "--exact",
  ], {
    env: {...process.env, AGRICOLA_E144_FIXTURE: fixture},
    stdio: "inherit",
    timeout: 240_000,
  });

  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({viewport: {width: 390, height: 850}, locale: "ja-JP"});
  await page.goto(base);
  await page.waitForFunction(() => !busy);
  const before = await load(page, fs.readFileSync(fixture));
  const offered = await postFrom(page, "/api/play", () => page.evaluate(() => request("/api/play", {
    space: "meeting_place",
    detail: {PlayMinor: {card_id: "B053"}},
  })));
  assert.equal(offered.decision.type, "wares_salesman");
  assert.equal(offered.decision.converter, "B053");
  assert.deepEqual(offered.decision.options.map(option => option.good), ["wood", "stone"]);
  assert.match(await page.locator("#notice").textContent(), /セールスマン.*葦1/);
  const pausedSave = await page.request.post(new URL("/api/save", base).href, {data: {}});
  assert.equal(pausedSave.ok(), true, await pausedSave.text());
  const pausedRestored = await load(page, (await pausedSave.json()).save_text);
  assert.deepEqual(pausedRestored.decision, offered.decision);
  assert.deepEqual(pausedRestored.public, offered.public);
  const choice = page.getByRole("button", {name: "石1を受け取る", exact: true});
  await choice.scrollIntoViewIfNeeded();
  const after = await postFrom(page, "/api/decision", () => choice.click());
  assert.equal(after.decision, null);
  assert.equal(after.public.players[0].supply.stone, before.public.players[0].supply.stone + 1);
  assert.equal(after.public.players[0].supply.reed, before.public.players[0].supply.reed + 1);
  const saved = await page.request.post(new URL("/api/save", base).href, {data: {}});
  assert.equal(saved.ok(), true, await saved.text());
  const resumed = await load(page, (await saved.json()).save_text);
  assert.deepEqual(resumed.public, after.public);
});
