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

async function submit(page, endpoint, act) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === endpoint && response.request().method() === "POST");
  await act();
  const response = await waiting;
  assert.equal(response.ok(), true, await response.text());
  const next = await response.json();
  await page.waitForFunction(() => state && !busy);
  return next;
}

function load(page, save) {
  return submit(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "shelter-cottar-synthetic.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  }));
}

async function save(page) {
  const response = await page.request.post(new URL("/api/save", base).href, {data: {}});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

function pick(page, name) {
  return submit(page, "/api/decision", () =>
    page.getByRole("button", {name, exact: true}).click());
}

async function confirmHarvest(page) {
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  return submit(page, "/api/harvest", () => page.locator("#confirm").click());
}

test("E122 and A001: both choices are human-controlled in the real browser", async t => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "agricola-shelter-e2e-"));
  t.after(() => fs.rmSync(tmp, {recursive: true, force: true}));
  const fixture = path.join(tmp, "saves.json");
  execFileSync("cargo", [
    "test", "--locked", "--lib", "generate_shelter_cottar_browser_fixtures", "--", "--ignored",
  ], {
    env: {...process.env, AGRICOLA_SHELTER_COTTAR_FIXTURE: fixture},
    stdio: "inherit",
    timeout: 240_000,
  });
  // Parse only the array of opaque save strings, never their 64-bit seed/hash data.
  const saves = JSON.parse(fs.readFileSync(fixture, "utf8"));
  assert.equal(saves.length, 2);
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  for (const {i, label, good, cell, build} of [
    {i: 0, label: "木材", good: "wood", cell: 2, build: true},
    {i: 0, label: "レンガ", good: "clay", cell: 2, build: false},
    {i: 1, label: "レンガ", good: "clay", cell: 3, build: true},
    {i: 1, label: "木材", good: "wood", cell: 3, build: false},
  ]) {
    const phase = i === 0 ? "ordinary turn" : "final worker and harvest";
    await t.test(`${phase}: ${build ? "build" : "decline"}`, async t => {
      const page = await browser.newPage({viewport: {width: 390, height: 850}, locale: "ja-JP"});
      t.after(() => page.close());
      await page.goto(base);
      await page.waitForFunction(() => state && !busy);
      const initial = await load(page, saves[i]);
      await page.locator('button[data-space="meeting_place"]').click();
      await page.locator("#minor").selectOption("A001");
      const cottar = await submit(page, "/api/play", () => page.locator("#confirm").click());
      assert.equal(cottar.decision.type, "shelter_cottar");
      assert.deepEqual(cottar.decision.options.map(option => option.good), ["wood", "clay"]);
      if (i === 0) assert.deepEqual((await load(page, await save(page))).decision, cottar.decision);

      const shelter = await pick(page, `${label}1を受け取る`);
      assert.equal(shelter.decision.type, "shelter_stable");
      assert.deepEqual(shelter.decision.valid_sites, [2, 3]);
      assert.notEqual(shelter.decision.decision_id, cottar.decision.decision_id);
      if (i === 0) assert.deepEqual((await load(page, await save(page))).decision, shelter.decision);
      let complete = await pick(page, build ? `マス${cell}に厩を建てる（無料）` : "辞退する");
      if (i === 1) {
        assert.equal(complete.harvest.phase, "feeding");
        assert.equal(complete.harvest.preview.players[0].farm[cell].stable, build);
        assert.equal(complete.harvest.preview.players[0].supply[good], initial.public.players[0].supply[good] + 1);
        assert.equal((await confirmHarvest(page)).harvest.phase, "breeding");
        complete = await confirmHarvest(page);
        assert.equal(complete.public.round, 5);
      }
      assert.equal(complete.public.players[0].farm[cell].stable, build);
      assert.equal(complete.public.players[0].farm[cell === 2 ? 3 : 2].stable, false);
      const other = good === "wood" ? "clay" : "wood";
      assert.equal(complete.public.players[0].supply[good], initial.public.players[0].supply[good] + 1);
      assert.equal(complete.public.players[0].supply[other], initial.public.players[0].supply[other]);
      const saved = await save(page);
      if (i === 1) {
        // The real save is private to this synthetic test player and is loaded
        // below unchanged. Inspect only its hand lists, never reserialize it.
        const hands = JSON.parse(saved).game.cards.hands;
        assert.equal(hands[0].filter(id => id === "A001").length, 0);
        assert.equal(hands[1].filter(id => id === "A001").length, 1);
        assert.equal(hands[2].filter(id => id === "A001").length, 0);
      }
      assert.deepEqual((await load(page, saved)).public, complete.public);
    });
  }
});
