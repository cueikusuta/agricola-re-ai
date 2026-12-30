"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  owner, playOccupationWithUi, reload, state,
} = require("./support/card-batch1.cjs");
const id="D152";
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
test("D152 Patron: no own-play credit, zero-food later occupations on both Lessons spaces, replay",{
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
  let view=(await dealWithCards(api,{players:4,cardIds:[id,"D141","D144"]})).view;
  const quiet=v=>idleAction(v,["day_laborer","fishing","meeting_place","traveling_players"])??idleAction(v);
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes("lessons"),quiet);
  const before=owner(view).supply.food;
  assert.equal(owner(view).played_cards.length,0);
  await reload(page);
  view=(await playOccupationWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.food,before,"initial regular Lesson is free; Patron never funds itself");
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
  // Ordinary non-food work and harvest feeding consume starting food; no
  // injection or debug setters. Extra Lessons costs two after the first job.
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&owner(v).supply.food===0&&
    v.legal.includes("extra_lessons"),quiet);
  assert.ok(view.detail_hints.extra_lessons.occupations.includes("D144"));
  await reload(page);
  const extra=await playOccupationWithUi(page,"D144","extra_lessons");
  assert.equal(extra.payload.space,"extra_lessons");
  assert.ok(actor(extra.view).played_cards.includes("D144"));
  assert.equal(actor(extra.view).supply.food,0,"+2 before the actual two-food fee");
  view=await finishHarvestApi(api,extra.view);
  await canonical();
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&owner(v).supply.food===0&&
    v.legal.includes("lessons"),quiet);
  assert.ok(view.detail_hints.lessons.occupations.includes("D141"));
  await reload(page);
  const normal=await playOccupationWithUi(page,"D141","lessons");
  assert.equal(normal.payload.space,"lessons");
  assert.ok(actor(normal.view).played_cards.includes("D141"));
  assert.equal(actor(normal.view).supply.food,1,"+2 before the actual one-food fee");
  view=await finishHarvestApi(api,normal.view);
  await canonical();
  assert.deepEqual(errors,[]);
});
