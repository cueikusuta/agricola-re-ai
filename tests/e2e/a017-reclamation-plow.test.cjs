"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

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

async function submit(page, route) {
  const reply = post(page, route);
  await page.locator("#confirm").click();
  const r = await reply;
  assert.ok(r.ok(), await r.text());
  await page.locator("#editor").waitFor({state:"hidden"});
  return r.json();
}

async function sheep(page, take) {
  const button = page.locator('#actions button[data-space="sheep_market"]');
  for (let i = 0; i < 8 && !await button.isVisible(); i++) {
    await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
  }
  await button.click();
  if (take) await page.locator("#pet").check();
  else await page.locator("#discard").fill("1");
  return submit(page, "/api/play");
}

async function answer(page, select) {
  await page.locator("#paidPlowDecision").click();
  assert.match(await page.locator("#editorTitle").textContent(), /開墾鋤/);
  await page.locator("#paidPlowCell").selectOption(select);
  return submit(page, "/api/decision");
}

test("A017: only after housing every accumulated animal, the owner chooses or declines", async t => {
  const chromeBin = process.env.AGRICOLA_CHROME_BIN;
  const browser = await chromium.launch({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  for (const fixture of ["fixture", "final"]) for (const accept of [false, true]) {
    await t.test(`${fixture} accept=${accept}`, async () => {
      const page = await browser.newPage();
      try {
        await page.goto(origin);
        const initial = await load(page, fixtures[fixture]), bytes = await save(page);
        const waiting = await sheep(page, true);
        const oldId = waiting.decision.decision_id;
        assert.equal(waiting.decision.source_card, "A017");
        assert.equal(waiting.decision.food_cost, 0);
        assert.deepEqual(frozen(waiting), frozen(initial));
        assert.equal(waiting.harvest, null);
        assert.ok(await page.locator("#saveGame").isDisabled());
        assert.ok(await page.locator("#quickSave").isDisabled());
        const refused = await send(page, "/api/save", {});
        assert.equal(refused.ok(), false);
        assert.match((await refused.json()).error, /開墾鋤/);
        assert.equal((await send(page, "/api/decision", {
          paid_plow: true, decision_id: oldId, cell: 0, player: 1,
        })).ok(), false);
        const cancelled = post(page, "/api/decision");
        await page.locator("#cancelPaidPlow").click();
        assert.ok((await cancelled).ok());
        const afterCancel = await save(page);
        assert.deepEqual(frozen(await load(page, afterCancel)), frozen(initial));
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
            await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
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
      } finally {
        await page.close();
      }
    });
  }
  await t.test("returning the only sheep never offers a field", async () => {
    const page = await browser.newPage();
    try {
      await page.goto(origin);
      await load(page, fixtures.fixture);
      const done = await sheep(page, false);
      assert.equal(done.decision, null);
      assert.equal(done.public.players[0].pet, null);
      assert.deepEqual(fields(done.public.players[0]), []);
    } finally {
      await page.close();
    }
  });
});
