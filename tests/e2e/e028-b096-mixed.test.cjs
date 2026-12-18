"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = route => new URL(route, origin).href;
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures/e028-b096-mixed-saves.json.gz"))));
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
async function finishRound(page, fixture) {
  await load(page, fixture.save_text);
  const action = page.locator(`#actions button[data-space="${fixture.space}"]`);
  for(let i=0;i<8&&!await action.isVisible();i++) {
    await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
  }
  await action.click();
  let current = await click(page, page.locator("#confirm"), "/api/play");
  for(const phase of ["feeding", "breeding"]) {
    assert.equal(current.harvest.phase, phase);
    await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
    current = await click(page, page.locator("#confirm"), "/api/harvest");
  }
  assert.equal(current.public.round, 5);
  return current;
}

test("E028 and B096: ordered owner choices and another seat's CPU reservations", async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await chromium.launch({
    ...(chrome ? {executablePath:chrome} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  for(const scenario of ["occupation-first","improvement-first","cpu"]) {
    await t.test(scenario, async () => {
      const page = await browser.newPage({viewport:{width:390,height:844}});
      try {
        await page.goto(origin);
        const round = await finishRound(page, scenario === "cpu" ? fixtures.cpu : fixtures.owner);
        if(scenario === "cpu") {
          assert.equal(round.decision, null);
          assert.equal(round.public.active_player, 0);
          assert.deepEqual(round.public.workers_placed,[0,0,0]);
          const bytes = await save(page);
          assert.equal((await load(page, bytes)).decision,null);
          return;
        }
        assert.equal(round.decision.type,"e028_b096_reservations");
        assert.ok(!round.decision.b096.cards.includes("A069"));
        const actions=page.locator("#actions");
        const occupation=actions.getByRole("button",{name:/A085/});
        const first=scenario==="occupation-first"?occupation:actions.getByRole("button",{name:"B096を辞退する",exact:true});
        const next=await click(page,first,"/api/decision");
        const bytes=await save(page);
        assert.equal((await load(page,bytes)).decision.decision_id,next.decision.decision_id);
        const old = await page.request.post(url("/api/decision"),{data:{decision_id:round.decision.decision_id,b096_card:null}});
        assert.equal(old.ok(),false);
        assert.equal(await save(page),bytes);
        const improvement = scenario==="occupation-first";
        assert.equal(next.decision.type,improvement?"b096_minor_improvement":"e028_free_occupation");
        if(improvement) assert.ok(next.decision.cards.includes("A069"));
        const finished = await click(page,improvement?actions.getByRole("button",{name:/A069/}):occupation,"/api/decision");
        assert.equal(finished.decision,null);
        assert.ok(!finished.hand.includes("A085"));
        assert.equal(finished.hand.includes("A069"),!improvement);
        assert.deepEqual(finished.public.workers_placed,[0,0,0]);
        const finalSave=await save(page);
        assert.deepEqual((await load(page,finalSave)).public,finished.public);
        assert.equal(await save(page),finalSave);
      } finally {
        await page.close();
      }
    });
  }
});
