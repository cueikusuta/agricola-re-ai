"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = route => new URL(route, origin).href;
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures/b096-d003-e018-private.json.gz"))));
const post = (page, route) => page.waitForResponse(r => r.url() === url(route) && r.request().method() === "POST");
const click = async (page, button, route) => {
  const pending = post(page, route);
  await button.click();
  const r = await pending;
  assert.ok(r.ok(), await r.text());
  await page.waitForFunction(() => !busy);
  return r.json();
};
async function load(page, saveText) {
  await page.waitForFunction(() => state !== null && !busy);
  const pending = post(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({name:"fixture.json",mimeType:"application/json",buffer:Buffer.from(saveText)});
  const r = await pending;
  assert.ok(r.ok(), await r.text());
  await page.waitForFunction(() => !busy);
  return r.json();
}
async function save(page) {
  const r = await page.request.post(url("/api/save"), {data:{}});
  assert.ok(r.ok(), await r.text());
  return (await r.json()).save_text;
}
test("Reserved D003 resolves before E018 in a real R7 game", async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await chromium.launch({
    ...(chrome ? {executablePath:chrome} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  for(const [plant, plow, mixed] of [[true,true,false],[false,false,false],[true,true,true],[false,false,true]]) {
    await t.test((mixed?"with E028: ":"alone: ")+(plant?"sow then pay":"decline both"), async () => {
      const page = await browser.newPage({viewport:{width:390,height:844}});
      try {
        await page.goto(origin);
        const before = await load(page, mixed?fixtures.mixed_save_text:fixtures.save_text);
        assert.equal(before.public.round, 7);
        const reserved = page.locator("#actions").getByRole("button",{name:/D003/});
        const sow = await click(page,reserved,"/api/decision");
        assert.equal(sow.decision.type,"furrows_sow");
        await page.locator("#furrowsDecision").click();
        await page.locator("#furrowsPlant").selectOption(plant?"0":"decline");
        const pending = await click(page,page.locator("#confirm"),"/api/decision");
        assert.equal(pending.decision.source_card,"E018");
        assert.equal(pending.decision.type,"paid_plow");
        await page.locator("#paidPlowDecision").click();
        await page.locator("#paidPlowCell").selectOption(plow?String(pending.decision.valid_sites[0]):"decline");
        let done = await click(page,page.locator("#confirm"),"/api/decision");
        assert.equal(done.public.players[0].supply.food,before.public.players[0].supply.food-Number(plow));
        assert.equal(done.public.players[0].supply.grain,before.public.players[0].supply.grain-Number(plant));
        if(mixed) {
          assert.equal(done.decision.type,"e028_free_occupation");
          const choice=done.decision.cards[0];
          const next=await save(page);
          assert.equal((await load(page,next)).decision.decision_id,done.decision.decision_id);
          done=await click(page,page.locator("#actions").getByRole("button",{name:new RegExp(choice)}),"/api/decision");
          assert.ok(done.public.players[0].played_cards.includes(choice));
        }
        assert.equal(done.decision,null);
        assert.deepEqual(done.public.workers_placed,before.public.workers_placed);
        assert.ok(!done.hand.includes("D003"));
        const bytes = await save(page);
        assert.deepEqual((await load(page,bytes)).public,done.public);
        assert.equal(await save(page),bytes);
      } finally {
        await page.close();
      }
    });
  }
});
