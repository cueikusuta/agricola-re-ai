"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,owner,
 openSpace,placeWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D150",setup="E2E_SETUP_D150";
const actor=v=>(v.harvest?.preview??v.public).players[0];
const url=route=>new URL(route,BASE).href;
const norm=s=>String(s).replace(/_/g,"").toLowerCase();
const used=v=>(v.public.used_by_player[0]??[]).map(norm);

test("D150 Godly Spouse: actual second worker family growth returns first placement and canonical replay",{timeout:360000},async t=>{
 const chrome=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
 t.after(()=>browser.close());
 const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
 const errors=[];page.on("pageerror",error=>errors.push(error.message));
 await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
 const api=apiFor(page),support=setupOccupation(setup,{wood:15,reed:10,food:30});
 let view=(await dealWithCards(api,{players:4,cardIds:[id,setup],overrides:{[setup]:support}})).view;
 const quiet=v=>idleAction(v,["meeting_place"])??idleAction(v);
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
 for(const card of [setup,id]){
  await reach("lessons");await reload(page);
  view=(await playOccupationWithUi(page,card)).view;
  assert.ok(actor(view).played_cards.includes(card));
  view=await finishHarvestApi(api,view);
 }
 await reach("farm_expansion");
 const room=view.detail_hints.farm_expansion.room_cells[0];
 assert.ok(Number.isInteger(room));
 await reload(page);await openSpace(page,"farm_expansion");
 await page.locator("#rooms").fill(String(room));
 let result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
 assert.equal(result.payload.space,"farm_expansion");
 assert.equal(actor(result.view).farm.filter(c=>c.tile==="Room").length,3);
 view=await finishHarvestApi(api,result.view);
 let triggered=false;
 for(let guard=0;guard<120&&!view.public.finished;guard++){
  if(view.harvest){view=await finishHarvestApi(api,view);continue;}
  if(view.decision)throw Error("unexpected decision "+view.decision.type);
  const growth=view.legal.includes("family_growth_with_room");
  if(growth&&view.public.workers_placed[0]===1&&owner(view).family===2){
   const before=view,first=used(view);
   assert.equal(first.length,1);
   assert.notEqual(first[0],"meetingplace");
   await reload(page);result=await placeWithUi(page,"family_growth_with_room");
   assert.equal(result.payload.space,"family_growth_with_room");
   view=result.view;
   assert.equal(view.public.round,before.public.round,"returned worker leaves work to do");
   assert.equal(actor(view).family,3);
   assert.equal(view.public.workers_placed[0],1,"growth was second, then first worker returned");
   assert.ok(!used(view).includes(first[0]),"first placement removed from owner's occupancy");
   assert.ok(used(view).includes("familygrowthwithroom"));
   await replay();
   const another=["forest","clay_pit","reed_bank","grain_seeds","day_laborer"].find(s=>view.legal.includes(s));
   assert.ok(another);
   await reload(page);result=await placeWithUi(page,another);
   assert.equal(result.payload.space,another,"returned first worker can take a later legal action");
   view=await finishHarvestApi(api,result.view);await replay();
   triggered=true;break;
  }
  const a=quiet(view);assert.ok(a);
  view=await api("/api/play",{space:a[0],detail:a[1]});
 }
 assert.ok(triggered,"an actual second-placement family growth must occur");
 assert.deepEqual(errors,[]);
});
