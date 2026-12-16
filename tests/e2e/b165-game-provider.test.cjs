"use strict";

const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fixture = gunzipSync(readFileSync(path.join(__dirname, "fixtures", "b165-web-save.json.gz")));
const chrome = process.env.AGRICOLA_CHROME_BIN;

async function body(response) {
  assert.ok(response.ok(), await response.text());
  return response.json();
}
function nextPost(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}
async function click(page, selector, endpoint) {
  const response = nextPost(page, endpoint);
  await page.locator(selector).click();
  const result = await body(await response);
  await page.waitForFunction(() => !busy);
  return result;
}
async function post(page, endpoint, data) {
  return page.request.post(new URL(endpoint, baseUrl).href, {data});
}
async function snapshot(page) {
  return body(await page.request.get(new URL("/api/state", baseUrl).href));
}
async function save(page) {
  return (await body(await post(page, "/api/save", {}))).save_text;
}
async function reject(page, endpoint, payload) {
  const before = await snapshot(page);
  assert.equal((await post(page, endpoint, payload)).ok(), false);
  assert.deepEqual(await snapshot(page), before);
}
async function load(page, data) {
  const response = nextPost(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name:"b165.json", mimeType:"application/json", buffer:Buffer.from(data),
  });
  const result = await body(await response);
  await page.waitForFunction(() => !busy);
  return result;
}
async function finishWork(page) {
  const tile = page.locator('#actions button[data-space="meeting_place"]');
  for (let i = 0; i < 8 && !await tile.isVisible(); i++) {
    const next = page.locator("#actionNav").getByRole("button", {name:"次へ",exact:true});
    assert.ok(await next.isEnabled());
    await next.click();
  }
  await tile.click();
  return click(page, "#confirm", "/api/play");
}
async function harvest(page) {
  await page.getByRole("button", {name:"収穫の詳細を指定",exact:true}).click();
  return click(page, "#confirm", "/api/harvest");
}

test("B165 Game Provider: owner choice before feeding, cancellation and real save replay", async t => {
  const browser = await chromium.launch({
    headless:true, args:["--no-sandbox"], ...(chrome ? {executablePath:chrome} : {channel:"chrome"}),
  });
  t.after(() => browser.close());
  for (const accept of [true, false]) await t.test(accept ? "one field for one boar" : "decline", async () => {
    const page = await browser.newPage();
    try {
      await page.goto(baseUrl);
      await page.waitForFunction(() => !busy);
      const initial = await load(page, fixture);
      const untouched = await save(page);
      const first = await finishWork(page);
      const offer = first.decision;
      assert.deepEqual(offer.fields, [2]);
      assert.equal(offer.type, "game_provider");
      assert.deepEqual(first.public, initial.public);
      await reject(page, "/api/save", {});
      const undone = await click(page, "#cancelGameProvider", "/api/decision");
      assert.deepEqual(undone.public, initial.public);
      assert.equal(await save(page), untouched);
      const resumed = await finishWork(page);
      const id = resumed.decision.decision_id;
      assert.notEqual(id, offer.decision_id);
      await reject(page, "/api/decision", {game_provider:true, decision_id:offer.decision_id, exchange:null});
      await reject(page, "/api/decision", {game_provider:true, decision_id:id, cancel:true, exchange:null});
      await reject(page, "/api/decision", {game_provider:true, decision_id:id,
        exchange:{fields:[2,2,2],placement:{animal:"boar",to_pastures:[],to_stables:[],pet:false,cook:0,discard:2}}});
      let feeding;
      if (accept) {
        await page.locator("#chooseGameProvider").click();
        await page.locator("#providerField_2").check();
        await page.locator("#pet").check();
        feeding = await click(page, "#confirm", "/api/decision");
      } else {
        feeding = await click(page, "#declineGameProvider", "/api/decision");
      }
      assert.equal(feeding.harvest.phase, "feeding");
      assert.equal(feeding.harvest.preview.players[0].pet, accept ? "boar" : null);
      assert.deepEqual(feeding.public, initial.public);
      const breeding = await harvest(page);
      assert.equal(breeding.harvest.phase, "breeding");
      assert.deepEqual(breeding.public, initial.public);
      const finished = await harvest(page);
      assert.equal(finished.public.round, 5);
      assert.equal(finished.public.players[0].pet, accept ? "boar" : null);
      const after = await save(page);
      assert.equal(after.includes("b165_exchange"), accept);
      assert.deepEqual((await load(page, after)).public, finished.public);
      assert.equal(await save(page), after);
    } finally { await page.close(); }
  });
});
