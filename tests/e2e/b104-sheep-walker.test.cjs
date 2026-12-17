"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const {join} = require("node:path");
const {gunzipSync} = require("node:zlib");
const {chromium} = require("playwright-core");

const url = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
// The replayable R4 game built by owner_turn() in tests/b104_sheep_walker.rs.
const board = gunzipSync(readFileSync(join(__dirname,"fixtures/b104-web-save.json.gz")));
const waitPost = (page, path) => page.waitForResponse(r =>
  new URL(r.url()).pathname === path && r.request().method() === "POST");

async function restore(page, bytes) {
  if(await page.locator("#editor").isVisible()) await page.locator("#cancel").click();
  const loaded = waitPost(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({name:"b104.json", mimeType:"application/json", buffer:bytes});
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
test("B104: exchange one farm sheep and choose a legal destination, without a worker", async t => {
  const browser = await chromium.launch(chrome ? {executablePath:chrome} : {channel:"chrome"});
  t.after(() => browser.close());
  const page = await browser.newPage({viewport:{width:390, height:844}, locale:"ja-JP"});
  page.setDefaultTimeout(8000);
  await page.goto(url);
  await page.waitForFunction(() => state !== null && !busy);
  const selector = page.locator("#freeKind");
  const offers = selector.locator('option[value^="exchange:"]');
  const labels = ["猪1（家）","猪1（厩2）","野菜1","石1"].map(name => "夢羊病者（B104） 家の羊1 → "+name);
  await t.test("mobile preview and cancellation leave the save unchanged", async () => {
    await restore(page,board);
    assert.match(await page.locator("#cardHelpBody").textContent(),/夢羊病者（B104）.*農場の羊1を猪1・野菜1・石1/);
    const before = await save(page);
    await page.locator("#free").click();
    assert.deepEqual(await offers.allTextContents(),labels);
    await selector.selectOption({label:labels[1]});
    assert.equal(await page.locator("#quantity").isVisible(),false);
    assert.equal(await page.locator("#freeExchangeDetail").textContent(),labels[1]);
    assert.ok(await page.locator("#editor").evaluate(el => el.scrollWidth <= el.clientWidth+1));
    const preview = waitPost(page,"/api/preview");
    await page.locator("#actionPreview").click();
    assert.deepEqual(await (await preview).json(),{legal:true});
    await selector.selectOption("DiscardGood");
    assert.equal(await page.locator("#quantity").isVisible(),true);
    await page.locator("#cancel").click();
    assert.equal(await save(page),before);
  });

  for (const [index,label] of labels.entries()) {
    await t.test(label+": handle the sheep once, then reload", async () => {
      const start = await restore(page,board);
      const other = start.public.players[1];
      await page.locator("#free").click();
      await selector.selectOption({label});
      const after = await trade(page);
      const player = after.public.players[0];
      assert.equal(player.pet,index===0 ? "boar":null);
      assert.equal(player.farm[2].stable_animal,index===1 ? "boar":null);
      assert.equal(player.supply.vegetable,index===2 ? 1:0);
      assert.equal(player.supply.stone,index===3 ? 1:0);
      await page.locator("#free").click();
      assert.deepEqual(await offers.allTextContents(),[]);
      await page.locator("#cancel").click();
      assert.deepEqual(after.public.workers_placed,start.public.workers_placed);
      assert.deepEqual(after.public.players[1],other);
      assert.equal(after.public.active_player,start.public.active_player);
      const saved = await save(page);
      const stale = await page.request.post(new URL("/api/free",url).href, {
        data:{action:start.free_action_hints.exchanges[index]}
      });
      assert.equal(stale.ok(),false);
      assert.equal(await save(page),saved);
      const loaded = await restore(page,Buffer.from(saved));
      assert.deepEqual(loaded.public,after.public);
      assert.equal(await save(page),saved);
    });
  }
});
