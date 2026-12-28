"use strict";

const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

async function postFrom(page, route, action) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === route && response.request().method() === "POST");
  await action();
  const response = await waiting;
  assert.equal(response.ok(), true, await response.text());
  const view = await response.json();
  await page.waitForFunction(() => !busy);
  return view;
}

function load(page, fixture) {
  return postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "c015.json", mimeType: "application/json", buffer: fs.readFileSync(fixture),
  }));
}

async function save(page) {
  const response = await page.request.post(new URL("/api/save", base).href, {data: {}});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

async function play(page, amount) {
  const tile = page.locator('#actions button[data-space="pig_market"]');
  for (let i=0;i<8 && !await tile.isVisible();i++) {
    await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
  }
  await tile.click();
  await page.locator("#pet").check();
  await page.locator("#discard").fill(String(amount-1));
  return postFrom(page,"/api/play",()=>page.locator("#confirm").click());
}
test("C015: build and select the new pasture in Chromium", async t => {
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),"agricola-c015-e2e-"));
  t.after(()=>fs.rmSync(dir,{recursive:true,force:true}));
  execFileSync("cargo",["test","c015"],{cwd:path.resolve(__dirname,"../.."),
    env:{...process.env,AGRICOLA_C015_FIXTURE_DIR:dir},stdio:"inherit",timeout:240000});
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  for(const final of [false,true]) {
    await t.test(final?"final worker":"ordinary worker",async()=>{
      const page=await browser.newPage({locale:"ja-JP"});
      try {
        await page.goto(base);
        await page.waitForFunction(() => state !== null && !busy);
        const initial=await load(page,path.join(dir,final?"final.json":"normal.json"));
        const wood=initial.public.players[0].supply.wood;
        const amount=initial.public.animal_accumulations.pig_market;
        const offer=await play(page,amount);
        assert.equal(offer.decision.type,"c015_fences");
        await page.locator("#c015FencesDecision").click();
        await page.locator("#pastures").fill("1");
        const child=await postFrom(page,"/api/decision",()=>page.locator("#confirm").click());
        assert.equal(child.decision.type,"c015_market_placement");
        assert.notEqual(child.decision.decision_id,offer.decision.decision_id);
        assert.deepEqual(child.decision.player_projection.pastures[0].cells,[1]);
        assert.equal(child.decision.player_projection.supply.wood,wood-4);
        if(final){
          assert.deepEqual(child.public,initial.public);
          const canceled=await postFrom(page,"/api/decision",()=>page.locator("#actions").getByRole("button",{name:"この手を取り消す",exact:true}).click());
          assert.deepEqual(canceled.public,initial.public);
          await play(page,amount);
          await page.locator("#c015FencesDecision").click();
          await page.locator("#pastures").fill("1");
          await postFrom(page,"/api/decision",()=>page.locator("#confirm").click());
        } else {
          const waiting=await save(page);
          const restored=await postFrom(page,"/api/load",()=>page.locator("#loadGame").setInputFiles({
            name:"c015-waiting.json",mimeType:"application/json",buffer:Buffer.from(waiting)}));
          assert.deepEqual(restored.decision,child.decision);
        }
        await page.locator("#c015MarketPlacement").click();
        await page.locator('#farmPicker [data-cell="1"]').click();
        assert.equal(await page.locator("#animalPastures").inputValue(),"0:1");
        await page.locator("#discard").fill(String(child.decision.amount-1));
        let after=await postFrom(page,"/api/decision",()=>page.locator("#confirm").click());
        if(final){
          assert.equal(after.harvest.phase,"feeding");
          assert.equal(after.harvest.preview.players[0].pastures[0].animal,"boar");
          for(const phase of ["feeding","breeding"]){
            assert.equal(after.harvest.phase,phase);
            await page.locator("#actions").getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
            after=await postFrom(page,"/api/harvest",()=>page.locator("#confirm").click());
          }
        }
        assert.equal(after.public.players[0].pastures[0].animal,"boar");
        assert.equal(after.public.players[0].supply.wood,wood-4);
        const saved=await save(page);
        const restored=await postFrom(page,"/api/load",()=>page.locator("#loadGame").setInputFiles({
          name:"c015-finished.json",mimeType:"application/json",buffer:Buffer.from(saved)}));
        assert.deepEqual(restored.public,after.public);
      }finally{await page.close();}
    });
  }
});
