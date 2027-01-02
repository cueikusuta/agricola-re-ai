"use strict";
// batch 27 before measurement

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/d095-web-saves.json.gz"))));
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

async function play(page) {
  const button = page.locator('#actions button[data-space="lessons"]');
  for (let i = 0; i < 8 && !await button.isVisible(); i++) {
    await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
  }
  await button.click();
  await page.locator("#occupation").selectOption("D095");
  return submit(page, "/api/play");
}

test("D095: the owner chooses an affordable major and its payment", async t => {
  const chromeBin = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  for (const caseId of ["normal", "final"]) {
    await t.test(caseId, async () => {
      const page = await browser.newPage();
      try {
        await page.goto(origin);
        const initial = await load(page, fixtures[caseId]), bytes = await save(page);
        const waiting = await play(page), oldId = waiting.decision.decision_id;
        assert.equal(waiting.decision.source_card, "D095");
        assert.equal(waiting.decision.type, "site_manager_purchase");
        assert.deepEqual(frozen(waiting), frozen(initial));
        assert.ok(await page.locator("#saveGame").isDisabled());
        assert.equal((await send(page, "/api/save", {})).ok(), false);
        assert.equal((await send(page, "/api/decision", {
          decision_id: oldId, cancel: true, option: 0, baking: [],
        })).ok(), false);
        const stillWaiting = await (await page.request.get(endpoint("/api/state"))).json();
        assert.equal(stillWaiting.decision.decision_id, oldId);
        assert.deepEqual(frozen(stillWaiting), frozen(initial));
        const cancelled = post(page, "/api/decision");
        await page.locator("#cancelSiteManager").click();
        assert.ok((await cancelled).ok());
        assert.equal(await save(page), bytes);
        const retry = await play(page), id = retry.decision.decision_id;
        assert.notEqual(id, oldId);
        for (const [idToSend, option, baking] of [
          [oldId, 0, []], [id, -1, []], [id, 9999, []],
        ]) assert.equal((await send(page, "/api/decision", {
          decision_id: idToSend, option, baking,
        })).ok(), false);
        const chosen = retry.decision.options.findIndex(o =>
          o.improvement === "fireplace2" && o.cost.food === 1 && o.cost.clay === 1);
        assert.ok(chosen >= 0);
        assert.equal((await send(page, "/api/decision", {
          decision_id: id, option: chosen, baking: [{improvement: "fireplace2", grain: 1}],
        })).ok(), false);
        assert.deepEqual(frozen(await (await page.request.get(endpoint("/api/state"))).json()), frozen(initial));
        await page.locator("#siteManagerDecision").click();
        await page.locator("#siteManagerChoice").selectOption(String(chosen));
        let done = await submit(page, "/api/decision");
        if (caseId === "final") {
          for (const phase of ["feeding", "breeding"]) {
            assert.equal(done.harvest.phase, phase);
            assert.deepEqual(frozen(done), frozen(initial));
            assert.ok(done.harvest.preview.players[0].improvements.includes("fireplace2"));
            await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
            done = await submit(page, "/api/harvest");
          }
        }
        assert.equal(done.decision, null);
        assert.ok(!done.hand.includes("D095"));
        assert.ok(done.public.players[0].improvements.includes("fireplace2"));
        assert.ok(!done.public.players[1].improvements.includes("fireplace2"));
        assert.ok(!done.public.players[0].cost_substitutions?.length);
        if (caseId === "normal") {
          assert.equal(done.public.players[0].supply.clay, initial.public.players[0].supply.clay - 1);
          assert.equal(done.public.players[0].supply.food, initial.public.players[0].supply.food - 1);
        }
        const after = await save(page);
        assert.deepEqual(frozen(await load(page, after)), frozen(done));
        assert.equal(await save(page), after);
      } finally {
        await page.close();
      }
    });
  }
  await t.test("no payable major still permits playing D095", async () => {
    const page = await browser.newPage();
    try {
      await page.goto(origin);
      await load(page, fixtures.no_affordable);
      const done = await play(page);
      assert.equal(done.decision, null);
      assert.ok(!done.hand.includes("D095"));
      assert.deepEqual(done.public.players[0].improvements, []);
    } finally {
      await page.close();
    }
  });
});
