"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,placeWithUi,playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D039",setup="E2E_SETUP_D039",url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
test("D039 Truffle Slicer: actual R8+ play, boar gate, purchase or decline and replay",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{wood:4,food:30});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  async function reach(space,min=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=min&&v.legal.includes(space)&&
      v.public.workers_placed[0]===0,idleAction);
  }
  await reach("lessons");await reload(page);
  view=(await playOccupationWithUi(page,setup)).view;view=await finishHarvestApi(api,view);
  await reach("meeting_place");
  assert.ok(view.public.round<8);
  const early=await page.request.post(url("/api/preview"),{data:{
    kind:"work",space:"meeting_place",detail:{PlayMinor:{card_id:id}},
  }});
  assert.ok(!early.ok()||!(await early.json()).legal);
  await reach("meeting_place",8);
  const wood=owner(view).supply.wood;
  await reload(page);view=(await playMinorWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));assert.equal(actor(view).supply.wood,wood-1);
  view=await finishHarvestApi(api,view);
  await reach("forest");
  const prior=owner(view).bonus_points??0;
  await reload(page);
  const negative=await placeWithUi(page,"forest");
  assert.equal(negative.view.decision,null,"without any boar the purchase is not offered");
  assert.equal(actor(negative.view).bonus_points??0,prior);
  view=await finishHarvestApi(api,negative.view);
  await reach("pig_market");
  const pigs=view.public.animal_accumulations.pig_market;
  assert.ok(pigs>=1);assert.equal(owner(view).pet??null,null);
  await reload(page);await openSpace(page,"pig_market");
  await page.locator("#pet").check();
  await page.locator("#discard").fill(String(pigs-1));
  const taken=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
  assert.equal(actor(taken.view).pet,"boar");
  view=await finishHarvestApi(api,taken.view);
  await reach("forest");
  const baseline=(await api("/api/save",{})).save_text;
  async function load(raw){
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    view=await response.json();await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
  }
  for(const accept of [true,false]){
    await load(baseline);
    const before=owner(view),pile=view.public.accumulations.forest;
    assert.equal(before.pet,"boar");
    const work=await placeWithUi(page,"forest");
    const decision=work.view.decision;
    assert.equal(decision?.source_card,id);
    assert.equal(decision.type,"spend_resource");assert.equal(decision.optional,true);
    assert.equal(decision.options.length,1);
    assert.deepEqual(decision.options[0].costs,[["food",1]]);
    assert.equal(decision.options[0].gain_points,1);
    const reply=await uiPost(page,"/api/decision",()=>page.locator(accept?"#spendResourceOption_0":"#spendResourceDecline").click());
    assert.equal(reply.payload.option_index,accept?0:null);
    const after=actor(reply.view);
    assert.equal(after.supply.wood,before.supply.wood+pile);
    assert.equal(after.supply.food,before.supply.food-Number(accept));
    assert.equal(after.bonus_points??0,(before.bonus_points??0)+Number(accept));
    assert.equal(after.pet,"boar");
    view=await finishHarvestApi(api,reply.view);
    const raw=(await api("/api/save",{})).save_text,saved=JSON.parse(raw),snapshot=view.public;
    await load(raw);assert.deepEqual(view.public,snapshot);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  }
  assert.deepEqual(errors,[]);
});
