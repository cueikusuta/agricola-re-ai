"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");
const {createProbe} = require("./support/probe-timings.cjs");
const __probe = createProbe();

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
// Canonical seed-2 four-player games from the B145 Rust setup. The R6/R14
// human has B145 and A016, the R3 human has 0 wood, and at R2 only seat 1
// has played A016. Share the catalog; preserve the 64-bit numbers verbatim.
const {catalog, games} = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "a016-web-saves.json.gz"),
)));
const posted = (page, url) => page.waitForResponse(r =>
  new URL(r.url()).pathname === url && r.request().method() === "POST");

async function load(page, text) {
  const sent = posted(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name: "fences.json", mimeType: "application/json", buffer: Buffer.from(text),
  });
  const response = await sent;
  assert.ok(response.ok(), await response.text());
  await page.waitForFunction(() => !busy && document.querySelector("#saveStatus")
    .textContent.startsWith("読み込みました"));
  return response.json();
}

async function save(page) {
  const response = await page.request.post(new URL("/api/save", baseUrl).href, {data: {}});
  assert.ok(response.ok(), await response.text());
  return (await response.json()).save_text;
}

async function open(page, space = "fencing") {
  const tile = page.locator('#actions button[data-space="' + space + '"]');
  for (let i = 0; i < 8 && !await tile.isVisible(); ++i)
    await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
  await tile.click();
  await page.locator("#pastures").fill("2");
}

async function preview(page, before, legal) {
  const sent = posted(page, "/api/preview");
  await page.locator("#actionPreview").click();
  const response = await sent;
  assert.deepEqual(await response.json(), {legal});
  await page.waitForFunction(() => !document.querySelector("#actionPreview").disabled);
  assert.ok(before === await save(page), "preview did not change the save");
  return response.request().postDataJSON().detail;
}

async function commit(page, before, payment, costs, fences = 4) {
  const detail = await preview(page, before, true);
  const sent = posted(page, "/api/play");
  await page.locator("#confirm").click();
  const response = await sent;
  assert.ok(response.ok(), await response.text());
  await page.locator("#editor").waitFor({state: "hidden"});
  assert.deepEqual(response.request().postDataJSON().detail, detail);
  const old = JSON.parse(before).game;
  const next = await save(page);
  const after = JSON.parse(next).game;
  const event = after.log.events[old.log.events.length].payload.Work.action.detail;
  if (payment === "auto") {
    assert.equal(event.WithCostSubstitution, undefined, "old action shape");
  } else {
    assert.deepEqual(event.WithCostSubstitution.plan.substitutions ?? [],
      payment === "wood" ? [] : [{material_from: "wood", material_to: "clay", amount: payment}]);
  }
  const actor = after.public.players[0];
  const initial = old.public.players[0].supply;
  assert.deepEqual(["wood", "clay", "reed"].map(k => initial[k] - actor.supply[k]), costs);
  assert.equal(actor.fences.length, fences);
  await load(page, next);
  assert.ok(next === await save(page), "the server replayed and re-saved the same game");
  return event;
}

load = __probe.wrap("load", load);
save = __probe.wrap("save", save);
open = __probe.wrap("open", open);
preview = __probe.wrap("preview", preview);
commit = __probe.wrap("commit", commit);

test("A016: the owner can choose clay for fences", async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  t.after(() => __probe.report("a016"));
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 410, height: 760}});
  t.after(() => page.close());
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", e => errors.push(String(e)));
  let booted = false;
  const run = (name, fixture, fn) => t.test(name, async () => {
    errors.length = 0;
    if (!booted) {
      await page.goto(baseUrl);
      await page.waitForFunction(() => state !== null && !busy);
      booted = true;
    }
    if (await page.locator("#editor").isVisible()) await page.keyboard.press("Escape");
    const initial = await load(page, games[fixture].replaceAll('"@catalog@"', () => catalog));
    await fn(page, await save(page), page.locator("#fenceTender"), initial);
    assert.deepEqual(errors, []);
  });
  for (const [tender, wood, clay] of [["auto", 4, 0], ["wood", 4, 0], [2, 2, 2], [4, 0, 4]]) {
    await run("fencing: " + tender, "fence", async (page, before, field) => {
      await open(page);
      assert.equal(await field.inputValue(), "auto");
      await field.selectOption(String(tender));
      if (tender === 2) await page.locator("#fenceAnimals").fill("なし:0");
      const event = await commit(page, before, tender, [wood, clay, 0]);
      if (tender === 2) assert.ok(event.WithCostSubstitution.detail.FenceDetailed);
    });
  }
  await run("overpayment is rejected, cancel clears the old plan", "fence", async (page, before, field) => {
    await open(page);
    await field.selectOption("2");
    await preview(page, before, true);
    await field.selectOption("5");
    assert.equal(await page.locator("#actionPreviewStatus").textContent(), "");
    await preview(page, before, false);
    const sent = posted(page, "/api/play");
    await page.locator("#confirm").click();
    assert.equal((await sent).ok(), false);
    await page.locator("#cancel").click();
    assert.ok(before === await save(page));
    await open(page);
    assert.equal(await field.inputValue(), "auto");
  });
  await run("zero wood: wood only fails, automatic covers the shortfall", "short", async (page, before, field) => {
    await open(page);
    await field.selectOption("wood");
    await preview(page, before, false);
    await field.selectOption("auto");
    await commit(page, before, "auto", [0, 4, 0]);
  });
  await run("another player's rule offers no payment choice", "other", async (page, before, field, initial) => {
    assert.ok(initial.public.players[1].played_cards.includes("A016"));
    await open(page);
    assert.equal(await field.count(), 0);
    await commit(page, before, "auto", [4, 0, 0]);
  });
  await run("farm redevelopment: outer fence choice and separate B145", "both", async (page, before, field) => {
    await open(page, "farm_redevelopment");
    await field.selectOption("2");
    await page.locator("#renovationTender").selectOption("wood");
    const event = await commit(page, before, 2, [3, 4, 0]);
    assert.equal(event.WithCostSubstitution.detail.WithConstructionPayment.payment, "Renovation");
  });
  await run("renovation without fences must not spend a leftover selection", "both", async (page, before, field) => {
    await open(page, "farm_redevelopment");
    await field.selectOption("2");
    await page.locator("#pastures").fill("");
    await page.locator("#confirm").click();
    assert.match(await page.locator("#editorHint").textContent(), /柵の支払いを自動/);
    assert.ok(before === await save(page));
    await field.selectOption("auto");
    await commit(page, before, "auto", [0, 2, 1], 0);
  });
});
