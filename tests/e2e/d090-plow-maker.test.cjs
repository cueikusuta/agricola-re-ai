"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
 owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D090",setup="E2E_SETUP_D090",url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const isField=c=>!!c.tile?.Field;
test("D090 Plow Maker: actual Farmland and Cultivation paid nondefault plow, decline and replay",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{food:30});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),idleAction);
  }
  for(const card of [setup,id]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;view=await finishHarvestApi(api,view);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text,saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);assert.deepEqual((await state(page)).public,view.public);
  }
  async function exercise(space,accept){
    await reach(space);
    const before=owner(view),count=before.farm.filter(isField).length;
    assert.ok(before.supply.food>=1);
    const hint=view.detail_hints[space];
    const cell=hint.plow_cells[0];assert.ok(Number.isInteger(cell));
    await reload(page);await openSpace(page,space);
    await page.locator(space==="farmland"?"#cell":"#plow").fill(String(cell));
    const placed=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    const d=placed.view.decision;assert.equal(d?.source_card,id);
    assert.equal(d.type,"paid_plow");
    assert.equal(d.player,0);
    assert.equal(d.food_cost,1);
    assert.ok(!d.valid_sites.includes(cell));
    assert.ok(d.valid_sites.length>=2,"own selectable alternative field sites");
    const chosen=d.valid_sites.at(-1),first=d.valid_sites[0];
    assert.notEqual(chosen,first);
    const button=page.locator("#paidPlowDecision");
    assert.match(await button.innerText(),/鋤鍛冶/);
    await button.click();
    await page.locator("#paidPlowCell").selectOption(accept?String(chosen):"decline");
    const result=await uiPost(page,"/api/decision",()=>page.locator("#confirm").click());
    assert.equal(result.payload.paid_plow,true);
    assert.equal(result.payload.decision_id,d.decision_id);
    assert.equal(result.payload.cell,accept?chosen:null);
    const p=actor(result.view);
    assert.ok(isField(p.farm[cell]));
    assert.equal(isField(p.farm[chosen]),accept);
    assert.equal(isField(p.farm[first]),false,"unused legal alternative not silently selected");
    assert.equal(p.farm.filter(isField).length,count+1+Number(accept));
    assert.equal(p.supply.food,before.supply.food-Number(accept));
    view=await finishHarvestApi(api,result.view);await replay();
  }
  await exercise("farmland",true);
  await exercise("farmland",false);
  await exercise("cultivation",true);
  assert.deepEqual(errors,[]);
});
