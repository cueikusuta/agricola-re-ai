// baseline round-trip measurement marker
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/a017-web-saves.json.gz"))));
const endpoint = route => new URL(route, origin).href;
const post = (page, route) => page.waitForResponse(r => r.url() === endpoint(route) && r.request().method() === "POST");
const fields = p => p.farm.flatMap((c,i) => c.tile?.Field ? [i] : []);
const frozen = v => ({public:v.public, hand:v.hand, history:v.last_actions});

async function send(page, route, data) {
  return page.request.post(endpoint(route), {data});
}

async function load(page, bytes) {
  await page.waitForFunction(() => state !== null && !busy);
  const loading = post(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({name:"fixture.json",mimeType:"application/json",buffer:Buffer.from(bytes)});
  const r = await loading;
  assert.ok(r.ok(),await r.text());
  await page.waitForFunction(() => !busy);
  return r.json();
}

async function save(page) {
  const r = await send(page, "/api/save", {});
  assert.ok(r.ok(), await r.text());
  return (await r.json()).save_text;
}

async function clickInPage(page, selector) {
  await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    if (!element || element.disabled) return false;
    element.click();
    return true;
  }, selector);
}

async function clickButton(page, label) {
  await page.waitForFunction(label => {
    const button = [...document.querySelectorAll("#actions button")]
      .find(button => button.textContent.trim() === label);
    if (!button || button.disabled) return false;
    button.click();
    return true;
  }, label);
}

async function settle(page, reply) {
  const r = await reply;
  assert.ok(r.ok(), await r.text());
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return r.json();
}

async function submit(page, route) {
  const reply = post(page, route);
  await page.waitForFunction(() => {
    const editor = document.querySelector("#editor");
    const button = document.querySelector("#confirm");
    if (!editor.open || !button || button.disabled) return false;
    button.click();
    return true;
  });
  return settle(page, reply);
}

async function sheep(page, take) {
  const reply = post(page, "/api/play");
  await page.waitForFunction(take => {
    if (!document.querySelector("#editor").open) {
      const tile = document.querySelector('#actions button[data-space="sheep_market"]');
      if (!tile) {
        const next = [...document.querySelectorAll("#actionNav button")]
          .find(button => button.textContent.trim() === "次へ");
        if (!next || next.disabled) throw new Error("sheep_market is available");
        next.click();
        return false;
      }
      if (tile.disabled) return false;
      tile.click();
      return false;
    }
    const confirm = document.querySelector("#confirm");
    const field = document.querySelector(take ? "#pet" : "#discard");
    if (!confirm || confirm.disabled || !field) return false;
    if (take) field.checked = true;
    else {
      field.value = "1";
      field.dispatchEvent(new Event("input", {bubbles: true}));
      field.dispatchEvent(new Event("change", {bubbles: true}));
    }
    confirm.click();
    return true;
  }, take);
  return settle(page, reply);
}

async function answer(page, select) {
  await clickInPage(page, "#paidPlowDecision");
  assert.match(await page.evaluate(() =>
    document.querySelector("#editorTitle").textContent), /開墾鋤/);
  await page.waitForFunction(value => {
    const element = document.querySelector("#paidPlowCell");
    if (!element || ![...element.options].some(option => option.value === value)) return false;
    element.value = value;
    element.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, select);
  return submit(page, "/api/decision");
}

test("A017: only after housing every accumulated animal, the owner chooses or declines", async t => {
  const chromeBin = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser();
  t.after(() => browser.close());
  let sharedPage = null;
  async function openPage() {
    if (!sharedPage) {
      sharedPage = await browser.newPage();
      await sharedPage.goto(origin);
    }
    return sharedPage;
  }
  t.after(() => sharedPage?.close());
  for (const fixture of ["fixture", "final"]) for (const accept of [false, true]) {
    await t.test(`${fixture} accept=${accept}`, async () => {
      const page = await openPage();
      const initial = await load(page, fixtures[fixture]), bytes = await save(page);
      const waiting = await sheep(page, true);
      const oldId = waiting.decision.decision_id;
      assert.equal(waiting.decision.source_card, "A017");
      assert.equal(waiting.decision.food_cost, 0);
      assert.deepEqual(frozen(waiting), frozen(initial));
      assert.equal(waiting.harvest, null);
      assert.deepEqual(await page.evaluate(() =>
        ["#saveGame", "#quickSave"].map(s => document.querySelector(s).disabled)), [true, true]);
      const refused = await send(page, "/api/save", {});
      assert.equal(refused.ok(), false);
      assert.match((await refused.json()).error, /開墾鋤/);
      assert.equal((await send(page, "/api/decision", {
        paid_plow: true, decision_id: oldId, cell: 0, player: 1,
      })).ok(), false);
      const cancelled = post(page, "/api/decision");
      await clickInPage(page, "#cancelPaidPlow");
      assert.ok((await cancelled).ok());
      assert.equal(await save(page), bytes);
      const retried = await sheep(page, true), id = retried.decision.decision_id;
      assert.notEqual(id, oldId);
      assert.equal((await send(page, "/api/decision", {
        paid_plow: true, decision_id: oldId, cell: null,
      })).ok(), false);
      const cell = retried.decision.valid_sites.at(-1);
      assert.notEqual(cell, retried.decision.valid_sites[0]);
      const invalid = initial.public.players[0].farm.findIndex(c => c.tile !== "Empty");
      assert.ok(invalid >= 0 && !retried.decision.valid_sites.includes(invalid));
      assert.equal((await send(page, "/api/decision", {
        paid_plow: true, decision_id: id, cell: invalid,
      })).ok(), false);
      let done = await answer(page, accept ? String(cell) : "decline");
      const expected = accept ? [cell] : [];
      if (fixture === "final") {
        for (const phase of ["feeding", "breeding"]) {
          assert.equal(done.harvest.phase, phase);
          assert.deepEqual(frozen(done), frozen(initial));
          assert.deepEqual(fields(done.harvest.preview.players[0]), expected);
          assert.equal(done.harvest.preview.players[0].pet, "sheep");
          await clickButton(page, "収穫の詳細を指定");
          done = await submit(page, "/api/harvest");
        }
        assert.equal(done.public.round, 8);
      }
      assert.equal(done.decision, null);
      assert.equal(done.public.players[0].pet, "sheep");
      assert.deepEqual(fields(done.public.players[0]), expected);
      const committed = await save(page);
      assert.deepEqual(frozen(await load(page, committed)), frozen(done));
      assert.equal(await save(page), committed);
    });
  }
  await t.test("returning the only sheep never offers a field", async () => {
    const page = await openPage();
    await load(page, fixtures.fixture);
    const done = await sheep(page, false);
    assert.equal(done.decision, null);
    assert.equal(done.public.players[0].pet, null);
    assert.deepEqual(fields(done.public.players[0]), []);
  });
});
