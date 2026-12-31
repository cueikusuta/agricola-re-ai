"use strict";

// Temporary profiling probe (AGRI-139). Measures the per-operation cost of the
// hot E2E files' fixtures. Not part of the acceptance suite.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const read = name => JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", name),
)));

function posted(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}

async function time(label, fn, out) {
  const started = Date.now();
  const value = await fn();
  out.push([label, Date.now() - started]);
  return value;
}

test("timing probe", {timeout: 300000}, async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 440, height: 780}});
  page.setDefaultTimeout(15000);
  const out = [];
  const t0 = Date.now();
  await page.goto(baseUrl);
  await page.waitForFunction(() => state !== null && !busy);
  out.push(["goto", Date.now() - t0]);

  async function load(save) {
    await page.waitForFunction(() => state !== null && !busy);
    const sent = posted(page, "/api/load");
    await page.locator("#loadGame").setInputFiles({
      name: "probe.json", mimeType: "application/json", buffer: Buffer.from(save),
    });
    const response = await sent;
    assert.equal(response.ok(), true, await response.text());
    await page.waitForFunction(() =>
      document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
    return response.json();
  }
  async function save() {
    const r = await page.request.post(new URL("/api/save", baseUrl).href, {data: {}});
    assert.equal(r.ok(), true, await r.text());
    return (await r.json()).save_text;
  }
  async function state() {
    const r = await page.request.get(new URL("/api/state", baseUrl).href);
    assert.equal(r.ok(), true);
    return r.json();
  }
  async function openWork(space) {
    const tile = page.locator('#actions button[data-space="' + space + '"]');
    for (let i = 0; i < 8 && !await tile.isVisible(); ++i) {
      await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
    }
    await tile.click();
  }

  const b145 = read("b145-web-saves.json.gz");
  const b145save = b145.games.one.replaceAll('"@catalog@"', () => b145.catalog);
  console.log("PROBE b145 save bytes " + b145save.length);
  await time("b145.load", () => load(b145save), out);
  const saved = await time("b145.save", () => save(), out);
  console.log("PROBE b145 saved bytes " + saved.length);
  await time("b145.state", () => state(), out);
  await time("b145.openWork", () => openWork("farm_expansion"), out);
  await time("b145.selectCell", () => page.locator('#farmPicker [data-cell="1"]').click(), out);
  await time("b145.tender", async () => {
    await page.locator("#roomTender1").selectOption("wood");
  }, out);
  await time("b145.preview", async () => {
    const sent = posted(page, "/api/preview");
    await page.locator("#actionPreview").click();
    const r = await sent;
    assert.equal(r.ok(), true);
    await r.json();
  }, out);
  await time("b145.play", async () => {
    const sent = posted(page, "/api/play");
    await page.locator("#confirm").click();
    const r = await sent;
    assert.equal(r.ok(), true);
    await r.json();
    await page.locator("#editor").waitFor({state: "hidden"});
  }, out);
  await time("b145.saveAgain", () => save(), out);
  await time("b145.loadSaved", () => load(saved), out);
  await time("b145.invalidPlay", async () => {
    const r = await page.request.post(new URL("/api/play", baseUrl).href,
      {data: {space: "farm_expansion", detail: {Build: {rooms: [1], stables: []}}}});
    assert.equal(r.ok(), false);
  }, out);
  await time("b145.reloadFresh", () => load(b145save), out);

  const e018 = read("e018-web-saves.json.gz");
  const e018save = e018.games.D066.join(e018.deck);
  console.log("PROBE e018 save bytes " + e018save.length);
  await time("e018.load", () => load(e018save), out);
  await time("e018.save", () => save(), out);
  await time("e018.state", () => state(), out);
  await time("e018.openMinor", async () => {
    const meeting = page.locator('#actions button[data-space="meeting_place"]');
    for (let i = 0; i < 8 && !await meeting.isVisible(); i += 1) {
      await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
    }
    await meeting.click();
    await page.locator("#minor").selectOption("D066");
  }, out);
  await time("e018.preview", async () => {
    const sent = posted(page, "/api/preview");
    await page.locator("#actionPreview").click();
    const r = await sent;
    assert.equal(r.ok(), true);
    await r.json();
  }, out);
  await time("e018.play", async () => {
    const sent = posted(page, "/api/play");
    await page.locator("#confirm").click();
    const r = await sent;
    assert.equal(r.ok(), true);
    await r.json();
    await page.locator("#editor").waitFor({state: "hidden"});
  }, out);
  for (let i = 0; i < 3; i += 1) {
    await time("e018.reject", async () => {
      const r = await page.request.post(new URL("/api/decision", baseUrl).href,
        {data: {paid_plow: true, decision_id: 999, cell: -1}});
      assert.equal(r.ok(), false);
      await state();
    }, out);
  }
  await time("e018.loadAgain", () => load(e018save), out);

  out.sort((a, b) => b[1] - a[1]);
  console.log("PROBE_RESULT " + JSON.stringify(out));
});
