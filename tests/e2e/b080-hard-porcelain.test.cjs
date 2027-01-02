"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const {join} = require("node:path");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const url = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
// The replayable R6 game built by owner_turn() in tests/b080_hard_porcelain.rs.
const board = gunzipSync(readFileSync(join(__dirname,"fixtures/b080-web-save.json.gz")));
const waitPost = (page, path) => page.waitForResponse(r =>
  new URL(r.url()).pathname === path && r.request().method() === "POST");

async function restore(page, bytes) {
  const loaded = waitPost(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({name:"b080.json", mimeType:"application/json", buffer:bytes});
  const r = await loaded;
  assert.equal(r.ok(), true);
  await page.waitForFunction(() => !busy);
  return r.json();
}
async function save(page) {
  const r = await page.request.post(new URL("/api/save",url).href, {data:{}});
  assert.equal(r.ok(),true);
  return (await r.json()).save_text;
}
async function trade(page) {
  const result = waitPost(page, "/api/free");
  await page.locator("#confirm").click();
  const r = await result;
  assert.equal(r.ok(),true);
  await page.locator("#editor").waitFor({state:"hidden"});
  return r.json();
}
test("B080: trade only affordable amounts without committing a worker", async t => {
  const browser = await connectBrowser(chrome ? {executablePath:chrome} : {channel:"chrome"});
  t.after(() => browser.close());
  const page = await browser.newPage({viewport:{width:390, height:844}, locale:"ja-JP"});
  page.setDefaultTimeout(8000);
  await page.goto(url);
  await page.waitForFunction(() => state !== null && !busy);
  const selector = page.locator("#freeKind");
  const offers = selector.locator('option[value^="exchange:"]');
  const labels = [2,3,4].map(n => "硬磁器（B080） 粘土"+n+" → 石"+(n-1));
  await t.test("mobile preview and cancellation leave the save unchanged", async () => {
    await restore(page,board);
    const before = await save(page);
    await page.locator("#free").click();
    assert.deepEqual(await offers.allTextContents(),labels);
    await selector.selectOption({label:labels[2]});
    assert.equal(await page.locator("#quantity").isVisible(),false);
    assert.ok(await page.locator("#editor").evaluate(el => el.scrollWidth <= el.clientWidth+1));
    const preview = waitPost(page,"/api/preview");
    await page.locator("#actionPreview").click();
    assert.deepEqual(await (await preview).json(),{legal:true});
    await selector.selectOption("DiscardGood");
    assert.equal(await page.locator("#quantity").isVisible(),true);
    await page.locator("#cancel").click();
    assert.equal(await save(page),before);
  });

  for (const clay of [2,3,4]) {
    await t.test("pay "+clay+" clay, refresh the available tiers and reload", async () => {
      const start = await restore(page,board);
      const other = start.public.players[1];
      await page.locator("#free").click();
      await selector.selectOption({label:labels[clay-2]});
      let after = await trade(page);
      const stock = after.public.players[0].supply;
      assert.deepEqual([stock.clay,stock.stone],[4-clay,clay-1]);
      await page.locator("#free").click();
      assert.deepEqual(await offers.allTextContents(), clay === 2 ? labels.slice(0,1) : []);
      if (clay === 2) {
        await selector.selectOption({label:labels[0]});
        after = await trade(page);
        assert.equal(after.public.players[0].supply.clay,0);
        assert.equal(after.public.players[0].supply.stone,2);
      } else {
        await page.locator("#cancel").click();
      }
      assert.deepEqual(after.public.workers_placed,start.public.workers_placed);
      assert.deepEqual(after.public.players[1],other);
      assert.equal(after.public.active_player,start.public.active_player);
      const saved = await save(page);
      const stale = await page.request.post(new URL("/api/free",url).href, {
        data:{action:start.free_action_hints.exchanges[2]}
      });
      assert.equal(stale.ok(),false);
      assert.equal(await save(page),saved);
      const loaded = await restore(page,Buffer.from(saved));
      assert.deepEqual(loaded.public,after.public);
      assert.equal(await save(page),saved);
    });
  }
});
