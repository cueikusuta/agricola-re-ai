"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,placeWithUi,playOccupationWithUi,reload,setupOccupation,state}=require("./support/card-batch1.cjs");
const id="D085",url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const rooms=p=>p.farm.filter(c=>c.tile==="Room").length;
test("D085 Reader: actual non-draft five/six occupation housing boundary and normal family growth",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const occs=Array.from({length:5},(_,i)=>"E2E_OCC_D085_"+i);
  const overrides=Object.fromEntries(occs.map((c,i)=>[c,setupOccupation(c,i===0?{food:30}:{})]));
  let view=(await dealWithCards(api,{players:2,cardIds:[id,...occs],overrides})).view;
  assert.ok(!view.public.draft_variant_enabled,"ordinary random deal, not draft");
  const quiet=v=>v.legal.includes("meeting_place")?["meeting_place","None"]:idleAction(v);
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),quiet);
  }
  for(const card of [occs[0],id,...occs.slice(1,4)]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;
    assert.ok(actor(view).played_cards.includes(card));view=await finishHarvestApi(api,view);
  }
  assert.equal(owner(view).played_cards.length,5);
  assert.equal(rooms(owner(view)),2);assert.equal(owner(view).family,2);
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&
    v.available.includes("family_growth_with_room"),quiet);
  assert.ok(!view.legal.includes("family_growth_with_room"),"five occupations do not give a room");
  await reach("lessons");await reload(page);
  view=(await playOccupationWithUi(page,occs[4])).view;
  view=await finishHarvestApi(api,view);
  assert.equal(owner(view).played_cards.length,6);
  assert.equal(rooms(owner(view)),2);
  assert.equal(owner(view).family,2,"housing capacity is not immediate family growth");
  await reach("family_growth_with_room");await reload(page);
  const result=await placeWithUi(page,"family_growth_with_room");
  assert.equal(result.payload.space,"family_growth_with_room");
  assert.equal(actor(result.view).family,3);
  assert.equal(rooms(actor(result.view)),2,"card slot is never a house room");
  view=await finishHarvestApi(api,result.view);
  const raw=(await api("/api/save",{})).save_text,saved=JSON.parse(raw);
  const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
  assert.ok(response.ok(),await response.text());
  assert.deepEqual((await response.json()).public,view.public);
  const again=JSON.parse((await api("/api/save",{})).save_text);
  assert.deepEqual(again.game.public,saved.game.public);
  assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  await reload(page);assert.deepEqual((await state(page)).public,view.public);
  assert.deepEqual(errors,[]);
});
