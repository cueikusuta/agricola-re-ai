"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,placeWithUi,playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D068", url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
for(const players of [2,4])test("D068 Small Basket: actual "+players+"p reed purchase or decline, board return and replay",{
  timeout:300000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page),a="E2E_SETUP_D068_A",b="E2E_SETUP_D068_B";
  let view=(await dealWithCards(api,{players,cardIds:[id,a,b],overrides:{
    [a]:setupOccupation(a,{food:20}),[b]:setupOccupation(b,{})}})).view;
  const quiet=v=>idleAction(v,["reed_bank"])??idleAction(v);
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space)&&
      v.public.workers_placed[0]===0,quiet);
  }
  for(const card of [a,b]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;view=await finishHarvestApi(api,view);
  }
  await reach("meeting_place");
  await reload(page);view=(await playMinorWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));view=await finishHarvestApi(api,view);
  await reach("reed_bank");
  const base=(await api("/api/save",{})).save_text;
  async function load(raw){
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    view=await response.json();await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
  }
  for(const accept of [true,false]){
    await load(base);
    const before={...owner(view).supply};
    const pile=view.public.accumulations.reed_bank;
    const round=view.public.round;assert.ok(pile>0);
    const result=await placeWithUi(page,"reed_bank");
    assert.equal(result.payload.space,"reed_bank");
    assert.equal(result.view.decision?.source_card,id);
    assert.equal(result.view.decision?.type,"after_worker_optional");
    const offer=result.view.decision;
    assert.equal(offer.action,"space_return_or_place_exchange");
    assert.equal(offer.cost_good,"reed");
    assert.equal(offer.cost_amount,1);
    assert.deepEqual(offer.gain_goods,[["vegetable",1]]);
    await load((await api("/api/save",{})).save_text);
    assert.deepEqual(view.decision,offer);
    const notice=await page.locator("#notice").textContent();
    assert.match(notice,/野菜/,"the real UI must describe the offered vegetable, not future food");
    const reply=await uiPost(page,"/api/decision",()=>page.locator(accept?"#afterWorkerOptionalAccept":"#afterWorkerOptionalDecline").click());
    assert.equal(reply.payload.confirmed,accept);
    const after=actor(reply.view).supply;
    assert.equal(after.reed,before.reed+pile-Number(accept));
    assert.equal(after.vegetable,before.vegetable+Number(accept));
    assert.equal(after.food,before.food);
    view=await finishHarvestApi(api,reply.view);
    assert.equal(view.public.round,round);
    // Zero accumulation entries are omitted from the public JSON map.
    assert.equal(view.public.accumulations.reed_bank??0,Number(accept&&players===4));
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);const snapshot=view.public;
    await load(raw);assert.deepEqual(view.public,snapshot);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  }
  assert.deepEqual(errors,[]);
});
