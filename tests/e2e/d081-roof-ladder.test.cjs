"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D081",setup="E2E_SETUP_D081";
const url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
test("D081 Roof Ladder: two ordinary house renovations without reed, one stone after each",{
  timeout:300000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{wood:4,clay:4,stone:3,food:30});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["reed_bank","western_quarry","eastern_quarry"]);
  async function reach(space,minRound=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=minRound&&
      v.legal.includes(space)&&v.public.workers_placed[0]===0,quiet);
  }
  await reach("lessons");
  await reload(page);view=(await playOccupationWithUi(page,setup)).view;
  view=await finishHarvestApi(api,view);
  await reach("meeting_place");
  const wood=owner(view).supply.wood;
  await reload(page);view=(await playMinorWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));assert.equal(actor(view).supply.wood,wood-1);
  view=await finishHarvestApi(api,view);
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);assert.deepEqual((await state(page)).public,view.public);
  }
  let priorRound=0;
  for(const material of ["clay","stone"]){
    await reach("house_redevelopment",priorRound+1);
    priorRound=view.public.round;
    const before={...owner(view).supply};
    assert.equal(before.reed,0,"ordinary reed cost would be unaffordable");
    await reload(page);await openSpace(page,"house_redevelopment");
    await page.locator("#buy").selectOption("");
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    const p=actor(result.view);
    assert.equal(String(p.house).toLowerCase(),material);
    assert.equal(p.supply.reed,0);
    assert.equal(p.supply.clay,before.clay-(material==="clay"?2:0));
    assert.equal(p.supply.stone,before.stone-(material==="stone"?2:0)+1);
    view=await finishHarvestApi(api,result.view);await replay();
  }
  assert.deepEqual(errors,[]);
});
