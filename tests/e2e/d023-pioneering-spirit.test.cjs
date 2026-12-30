"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,owner,
 openSpace,playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D023",setup="E2E_SETUP_D023",space="pioneering_spirit",url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];

test("D023 Pioneering Spirit: real R3–5 renovation, R6–8 three options and R9 expiry",{timeout:360000},async t=>{
 const chrome=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
 t.after(()=>browser.close());
 const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
 const errors=[];page.on("pageerror",error=>errors.push(error.message));
 await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
 const api=apiFor(page),support=setupOccupation(setup,{wood:6,clay:5,reed:3,food:30});
 let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
 const quiet=v=>idleAction(v,["meeting_place"])??idleAction(v);
 const ready=(v,s)=>!v.harvest&&!v.decision&&v.legal.includes(s);
 async function reach(s,round=1){
  view=await advanceUntil(api,view,v=>ready(v,s)&&v.public.round>=round,quiet);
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
 await reach("meeting_place");await reload(page);
 view=(await playMinorWithUi(page,id)).view;
 assert.ok(actor(view).played_cards.includes(id));
 assert.ok(view.public.round<=2);assert.ok(!view.legal.includes(space));
 view=await finishHarvestApi(api,view);
 await reach("lessons");await reload(page);
 view=(await playOccupationWithUi(page,setup)).view;view=await finishHarvestApi(api,view);
 await reach("farm_expansion");
 const cell=view.detail_hints.farm_expansion.stable_cells[0];assert.ok(Number.isInteger(cell));
 await reload(page);await openSpace(page,"farm_expansion");
 await page.locator("#stables").fill(String(cell));
 let result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
 assert.equal(actor(result.view).farm[cell].stable,true);
 view=await finishHarvestApi(api,result.view);
 await reach(space,3);
 assert.ok(view.public.round>=3&&view.public.round<=5);
 const before={...owner(view).supply};
 await reload(page);await openSpace(page,space);
 await page.locator("#psKind").selectOption("renovate");
 result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
 assert.equal(result.payload.space,space);
 assert.equal(actor(result.view).house,"clay");
 assert.equal(actor(result.view).supply.clay,before.clay-2);
 assert.equal(actor(result.view).supply.reed,before.reed-1);
 view=await finishHarvestApi(api,result.view);await replay();
 for(const [round,choice] of [[6,"vegetable"],[7,"boar"],[8,"cattle"]]){
  await reach(space,round);assert.equal(view.public.round,round);
  const pre=owner(view);
  await reload(page);await openSpace(page,space);await page.locator("#psKind").selectOption(choice);
  if(choice==="boar"){assert.equal(pre.pet??null,null);await page.locator("#psPet").check();}
  if(choice==="cattle"){assert.equal(pre.farm[cell].stable_animal??null,null);await page.locator("#psStables").fill(String(cell));}
  result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
  assert.equal(result.payload.space,space);
  if(choice==="vegetable")assert.equal(actor(result.view).supply.vegetable,pre.supply.vegetable+1);
  if(choice==="boar")assert.equal(actor(result.view).pet,"boar");
  if(choice==="cattle")assert.equal(actor(result.view).farm[cell].stable_animal,"cattle");
  if(result.view.public.round===round)assert.ok(!result.view.legal.includes(space));
  view=await finishHarvestApi(api,result.view);await replay();
 }
 view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=9,quiet);
 assert.ok(!view.legal.includes(space));assert.deepEqual(errors,[]);
});
