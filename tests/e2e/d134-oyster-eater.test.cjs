"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,placeWithUi,playOccupationWithUi,reload,state}=require("./support/card-batch1.cjs");
const id="D134";
const url=route=>new URL(route,BASE).href;
const points=v=>owner(v).bonus_points??0;
const fish=(v,seat)=>(v.public.used_by_player?.[seat]??[]).includes("fishing");

test("D134 Oyster Eater: genuine Fishing point, skipped owner placement stays available, replay",{
 timeout:360000,
},async t=>{
 const chrome=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
 t.after(()=>browser.close());
 const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
 const errors=[];
 page.on("pageerror",error=>errors.push(error.message));
 await page.goto(BASE);
 await page.waitForFunction(()=>!!state&&!busy);
 const api=apiFor(page);
 let view=(await dealWithCards(api,{players:3,cardIds:[id]})).view;
 const quiet=v=>idleAction(v,["fishing"])??idleAction(v);
 view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes("lessons"),quiet);
 await reload(page);
 view=(await playOccupationWithUi(page,id)).view;
 view=await finishHarvestApi(api,view);
 assert.ok(owner(view).played_cards.includes(id));
 async function replay(){
  const raw=(await api("/api/save",{})).save_text;
  const saved=JSON.parse(raw);
  const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
  assert.ok(response.ok(),await response.text());
  assert.deepEqual((await response.json()).public,view.public);
  const again=JSON.parse((await api("/api/save",{})).save_text);
  assert.deepEqual(again.game.public,saved.game.public);
  assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  await reload(page);
  assert.deepEqual((await state(page)).public,view.public);
 }
 view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.workers_placed[0]===0&&v.legal.includes("fishing"),quiet);
 const before=view;
 const pile=before.public.accumulations.fishing;
 assert.ok(pile>0);
 await reload(page);
 const result=await placeWithUi(page,"fishing");
 view=result.view;
 assert.equal(result.payload.space,"fishing");
 assert.equal(view.public.round,before.public.round);
 assert.equal(points(view),points(before)+1);
 assert.equal(owner(view).supply.food,owner(before).supply.food+pile);
 assert.equal(view.public.workers_placed[0],1,"the skipped second person was not consumed");
 for(const seat of [1,2])assert.equal(view.public.workers_placed[seat],view.public.work_quota[seat],
  "the skip allows actual other seats to finish before the owner acts again");
 assert.ok(view.legal.length>0,"the skipped person can still work this round");
 await replay();
 const neutral=["forest","clay_pit","reed_bank","grain_seeds","day_laborer"].find(s=>view.legal.includes(s));
 assert.ok(neutral);
 await reload(page);
 const next=await placeWithUi(page,neutral);
 assert.equal(next.payload.space,neutral,"the deferred person commits a real later placement");
 view=await finishHarvestApi(api,next.view);
 await replay();
 // Other-seat trigger is identified from actual occupied spaces, never inferred
 // solely from a point delta. A subsequent first worker gives CPU the chance.
 let cross=false,negative=false;
 for(let guard=0;guard<90&&!view.public.finished&&!(cross&&negative);guard++){
  if(view.harvest){view=await finishHarvestApi(api,view);continue;}
  if(view.decision)throw Error("unexpected decision "+view.decision.type);
  const space=["forest","clay_pit","reed_bank","grain_seeds"].find(s=>view.legal.includes(s));
  if(view.public.workers_placed[0]!==0||!space||[0,1,2].some(seat=>fish(view,seat))){
   const a=quiet(view); if(!a)break;
   view=await api("/api/play",{space:a[0],detail:a[1]});
   continue;
  }
  const prior=view;
  await reload(page);
  view=(await placeWithUi(page,space)).view;
  assert.equal(view.public.round,prior.public.round);
  const visits=[1,2].filter(seat=>fish(view,seat)&&!fish(prior,seat));
  assert.ok(visits.length<=1);
  assert.equal(points(view),points(prior)+visits.length,"only actual Fishing pays D134");
  if(visits.length){cross=true;assert.equal(view.public.workers_placed[0],1);await replay();}
  else negative=true;
 }
 assert.ok(cross,"actual opponent Fishing covered");
 assert.ok(negative,"actual non-Fishing covered");
 assert.deepEqual(errors,[]);
});
