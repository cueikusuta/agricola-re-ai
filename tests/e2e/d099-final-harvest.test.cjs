"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures", "d099-web-saves.json.gz"))));

async function checked(response) {
  assert.ok(response.ok(), await response.text());
  return response.json();
}
function post(page, endpoint, data) {
  return page.request.post(new URL(endpoint, origin).href, {data});
}
function responseFor(page, endpoint) {
  return page.waitForResponse(response => new URL(response.url()).pathname === endpoint
    && response.request().method() === "POST");
}
async function load(page, save) {
  await page.waitForFunction(() => !busy);
  const sent = responseFor(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name:"d099-actual-replay.json", mimeType:"application/json", buffer:Buffer.from(save),
  });
  const state = await checked(await sent);
  await page.waitForFunction(() => !busy);
  return state;
}
async function click(page, element, endpoint) {
  const sent = responseFor(page, endpoint);
  await element.click();
  const state = await checked(await sent);
  await page.waitForFunction(() => !busy);
  return state;
}
async function save(page) {
  return (await checked(await post(page, "/api/save", {}))).save_text;
}

test("D099 offers the owner a final harvest clay payment", async t => {
  const browser = await chromium.launch({
    ...(chromeBin ? {executablePath:chromeBin} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  for (const [tag, count] of [["human_last", 2], ["cpu_last_pending", 0], ["cpu_last_pending", 1]]) {
    await t.test(`${tag}, choose ${count}`, async () => {
      const page = await browser.newPage();
      try {
        await page.goto(origin);
        let view = await load(page, fixtures[tag].save);
        if (tag === "human_last") {
          const space = fixtures.human_last.space;
          const tile = page.locator(`#actions button[data-space="${space}"]`);
          for (let p=0; p<8 && !await tile.isVisible(); p++) {
            await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
          }
          await tile.click();
          view = await click(page,page.locator("#confirm"),"/api/play");
          assert.equal(view.harvest.phase,"feeding");
          assert.equal(view.decision,null);
          for (const phase of ["breeding",null]) {
            await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
            view = await click(page,page.locator("#confirm"),"/api/harvest");
            assert.equal(view.harvest?.phase ?? null,phase);
          }
        } else {
          assert.equal(view.public.active_player,1);
        }
        assert.equal(view.public.finished,false);
        assert.equal(view.decision.type,"final_harvest_bonus");
        assert.equal(view.decision.maximum,2);
        assert.equal(view.decision.player,0);
        assert.equal(view.public.players[0].feeding_phases_completed,6);
        const before = await save(page);
        const id = view.decision.decision_id;
        for (const bad of [
          {decision_id:id,count:3}, {decision_id:id+1,count}, {decision_id:id,count,cancel:true},
          {decision_id:id,count:-1}, {decision_id:id,confirmed:true},
        ]) {
          assert.equal((await post(page,"/api/decision",bad)).ok(),false);
          assert.equal(await save(page),before);
        }
        const restored = await load(page,before);
        assert.deepEqual(restored.decision,view.decision);
        const done = await click(page,page.locator(`#finalHarvestBonus${count}`),"/api/decision");
        assert.equal(done.public.finished,true);
        assert.equal(done.public.players[0].supply.clay,view.public.players[0].supply.clay-count);
        assert.equal(done.public.players[0].bonus_points ?? 0,count);
        assert.deepEqual(done.public.players[1],view.public.players[1]);
        assert.equal((await post(page,"/api/decision",{decision_id:id,count})).ok(),false);
        const saved = await save(page);
        assert.equal((await load(page,saved)).public.finished,true);
        assert.equal(await save(page),saved);
      } finally {
        await page.close();
      }
    });
  }
});
