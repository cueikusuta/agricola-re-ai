"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,placeWithUi,playOccupationWithUi,reload,state}=require("./support/card-batch1.cjs");
const id="D139";
const url=route=>new URL(route,BASE).href;
const used=(v,seat)=>v.public.used_by_player?.[seat]??[];
const norm=s=>String(s).replace(/_/g,"").toLowerCase();
const meeting=(v,seat)=>used(v,seat).some(s=>norm(s)==="meetingplace");

test("D139 Chairman: owner and actual other-seat Meeting Place incomes, ordinary negative and replay",{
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
  const quiet=v=>idleAction(v,["meeting_place"])??idleAction(v);
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes("lessons"),quiet);
  await reload(page);
  view=(await playOccupationWithUi(page,id)).view;
  assert.ok((view.harvest?.preview??view.public).players[0].played_cards.includes(id));
  view=await finishHarvestApi(api,view);
  async function canonical(){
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
  // The actual owner uses Meeting Place once. Base food (normally zero) and
  // the card's +1 are separate. The CPU has only inert cards.
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.workers_placed[0]===0&&
    v.legal.includes("meeting_place"),quiet);
  const prior=owner(view).supply.food;
  const native=view.public.accumulations.meeting_place??0;
  await reload(page);
  const own=await placeWithUi(page,"meeting_place");
  assert.equal(own.payload.space,"meeting_place");
  assert.equal(owner(own.view).supply.food,prior+native+1);
  assert.ok(meeting(own.view,0));
  view=own.view;
  await canonical();

  let cross=false, negative=false;
  // Advance genuine browser sessions and use non-food spaces on a first hand.
  // Only classify actual same-round first CPU placements, not inferred phases.
  for(let step=0;step<40&&!view.public.finished;step++){
    if(view.harvest){view=await finishHarvestApi(api,view);continue;}
    if(view.decision)throw Error("unexpected decision "+view.decision.type);
    const space=["forest","clay_pit","reed_bank","grain_seeds"].find(s=>view.legal.includes(s));
    if(view.public.workers_placed[0]!==0||!space||
      view.public.players.some((_,seat)=>meeting(view,seat))){
      const next=quiet(view);
      if(!next)break;
      view=await api("/api/play",{space:next[0],detail:next[1]});
      continue;
    }
    const before=view;
    await reload(page);
    const result=await placeWithUi(page,space);
    view=result.view;
    assert.equal(view.public.round,before.public.round);
    const visitors=[1,2].filter(seat=>meeting(view,seat)&&!meeting(before,seat));
    assert.ok(visitors.length<=1,"Meeting Place is one space");
    assert.equal(owner(view).supply.food,owner(before).supply.food+visitors.length);
    if(visitors.length===1){
      const seat=visitors[0];
      assert.equal(view.public.workers_placed[seat],before.public.workers_placed[seat]+1);
      assert.equal(view.public.players[seat].supply.food,before.public.players[seat].supply.food+
        (before.public.accumulations.meeting_place??0)+1);
      cross=true;
      await canonical();
    }else negative=true;
    if(cross&&negative)break;
  }
  assert.equal(cross,true,"an actual other seat must have occupied Meeting Place");
  assert.equal(negative,true,"ordinary same-round non-Meeting actions must pay no Chairman food");
  assert.deepEqual(errors,[]);
});
