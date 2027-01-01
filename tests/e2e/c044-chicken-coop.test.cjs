"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fixture = () => gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures/c044-growth-web-save.json.gz")));
const api = (page, route) => page.waitForResponse(r => new URL(r.url()).pathname === route && r.request().method() === "POST");

async function load(page, buffer) {
  const loaded = api(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({name:"fixture.json", mimeType:"application/json", buffer});
  const reply = await loaded;
  assert.ok(reply.ok(), await reply.text());
  await page.waitForFunction(() => state !== null && !busy);
  return reply.json();
}

async function save(page) {
  const reply = await page.request.post(new URL("/api/save", origin).href, {data:{}});
  assert.ok(reply.ok(), await reply.text());
  return (await reply.json()).save_text;
}

test("C044: a real growth action lets the owner choose the wood or clay payment", async t => {
  const executablePath = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({...(executablePath ? {executablePath} : {channel:"chrome"}),headless:true});
  t.after(() => browser.close());
  for(const [option,material] of [["0","wood"],["1","clay"]]) await t.test(material, async () => {
    const page = await browser.newPage({viewport:{width:390,height:844}});
    try {
      await page.goto(origin);
      await page.waitForFunction(()=>state !== null && !busy);
      const initial = await load(page, fixture());
      const baseline = await save(page);
      const space = page.locator('#actions button[data-space="family_growth_with_room"]');
      for(let i=0;i<8&&!await space.isVisible();i++)
        await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
      await space.click();
      assert.equal(await page.locator("#coopPayment").isVisible(), false);
      await page.locator("#minor").selectOption("C044");
      const payment = page.locator("#coopPayment");
      await payment.waitFor({state:"visible"});
      assert.deepEqual(await payment.locator("option").allTextContents(), ["資材を選ぶ","葦1＋木2","葦1＋レンガ2"]);
      await payment.selectOption(option);
      await page.locator("#cancel").click();
      assert.equal(await save(page), baseline);
      await space.click();
      await page.locator("#minor").selectOption("C044");
      await payment.selectOption(option);
      const response = api(page, "/api/play");
      await page.locator("#confirm").click();
      const result = await response;
      assert.ok(result.ok(), await result.text());
      const v = await result.json();
      const before = initial.public.players[0], after = v.public.players[0];
      assert.equal(after.family, before.family + 1);
      assert.equal(after.card_points, before.card_points + 1);
      assert.equal(after.supply.reed, before.supply.reed - 1);
      for(const good of ["wood","clay"])assert.equal(after.supply[good], before.supply[good] - (good === material ? 2 : 0));
      const bytes = await save(page);
      const resumed = await load(page, Buffer.from(bytes));
      assert.deepEqual(resumed.public, v.public);
      assert.equal(await save(page), bytes);
    } finally { await page.close(); }
  });
});
