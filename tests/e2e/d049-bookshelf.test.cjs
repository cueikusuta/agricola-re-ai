"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,owner,
 playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state}=require("./support/card-batch1.cjs");
const id="D049",url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];

test("D049 Bookshelf: legal prerequisite, prepayment from zero food and repeated occupation gain",{timeout:360000},async t=>{
 const chrome=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
 t.after(()=>browser.close());
 const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
 const errors=[];page.on("pageerror",error=>errors.push(error.message));
 await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
 const api=apiFor(page);
 const cards=Array.from({length:5},(_,i)=>"E2E_D049_OCC_"+i);
 const overrides=Object.fromEntries(cards.map((c,i)=>[c,setupOccupation(c,i===0?{wood:2,food:2}:{})]));
 let view=(await dealWithCards(api,{players:2,cardIds:[id,...cards],overrides})).view;
 const quiet=v=>idleAction(v,["fishing","day_laborer","meeting_place","traveling_players"])??idleAction(v);
 async function reach(space){
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),quiet);
 }
 async function replay(){
  const raw=(await api("/api/save",{})).save_text;
  const saved=JSON.parse(raw);
  const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
  assert.ok(response.ok(),await response.text());assert.deepEqual((await response.json()).public,view.public);
  const again=JSON.parse((await api("/api/save",{})).save_text);
  assert.deepEqual(again.game.public,saved.game.public);
  assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  await reload(page);assert.deepEqual((await state(page)).public,view.public);
 }
 for(const c of cards.slice(0,3)){
  await reach("lessons");await reload(page);
  const result=await playOccupationWithUi(page,c);
  assert.ok(actor(result.view).played_cards.includes(c));
  view=await finishHarvestApi(api,result.view);
 }
 await reach("meeting_place");
 const wood=owner(view).supply.wood;
 await reload(page);const played=await playMinorWithUi(page,id);
 view=played.view;
 assert.ok(actor(view).played_cards.includes(id));
 assert.equal(actor(view).supply.wood,wood-1);
 view=await finishHarvestApi(api,view);
 // Exhaust initial food through actual feeding before testing the
 // prepayment path. Auxiliary dealt cards give no food on these plays.
 view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes("lessons")&&
  owner(v).supply.food===0,quiet);
 for(const c of cards.slice(3)){
  await reach("lessons");
  const before=owner(view).supply.food;
  if(c===cards[3])assert.equal(before,0,"the usual paid Lessons cannot be afforded before D049");
  await reload(page);const result=await playOccupationWithUi(page,c);
  assert.ok(actor(result.view).played_cards.includes(c));
  assert.equal(actor(result.view).supply.food,before+2,"grant 3 before the ordinary 1-food Lessons cost");
  view=await finishHarvestApi(api,result.view);await replay();
 }
 assert.deepEqual(errors,[]);
});
