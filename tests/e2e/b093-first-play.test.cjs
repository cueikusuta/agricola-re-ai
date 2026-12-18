"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const url = route => new URL(route, origin).href;
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures/b093-first-play-saves.json.gz"))));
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
  await page.locator("#loadGame").setInputFiles({name:"b093.json",mimeType:"application/json",buffer:Buffer.from(saveText)});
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

test("B093 owner funds consecutive round spaces and resolves the R2 delivery", async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await chromium.launch({
    ...(chrome ? {executablePath:chrome} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  for (const name of ["funded","constrained"]) {
    await t.test(name, async () => {
      const page = await browser.newPage({viewport:{width:390,height:844}});
      try {
        await page.goto(origin);
        const initial=await load(page,fixtures[name]);
        const more=name==="funded", all=more?[[2,3],[2,3,4],[2,3,4,5]]:[[2,3]];
        assert.deepEqual(initial.detail_hints.lessons.b093_rounds,all);
        const lessons=page.locator('#actions button[data-space="lessons"]');
        for(let i=0;i<8&&!await lessons.isVisible();i++) {
          await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
        }
        await lessons.click();
        await page.locator("#occupation").selectOption("B093");
        const choice=page.locator("#b093Rounds");
        assert.equal(await choice.locator("option").count(),all.length);
        await choice.selectOption(more?"2":"0");
        const r2=await click(page,page.locator("#confirm"),"/api/play");
        assert.equal(r2.public.round,2);
        assert.equal(r2.decision.type,"b093_round_action");
        assert.equal(r2.public.players[0].supply.food,0);
        const paused=await save(page);
        assert.equal((await load(page,paused)).decision.decision_id,r2.decision.decision_id);
        const done=await click(page,page.getByRole("button",{name:"食料だけ受け取る",exact:true}),"/api/decision");
        assert.equal(done.public.round,2);
        assert.equal(done.decision,null);
        assert.equal(done.public.players[0].supply.food,1);
        assert.deepEqual(Object.keys(done.public.players[0].round_space_deliveries),more?["3","4","5"]:["3"]);
        const bytes=await save(page);
        assert.deepEqual((await load(page,bytes)).public,done.public);
        assert.equal(await save(page),bytes);
      } finally {
        await page.close();
      }
    });
  }
});
