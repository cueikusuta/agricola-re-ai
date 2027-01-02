"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  owner, playOccupationWithUi, reload, setupOccupation, state, uiPost,
} = require("./support/card-batch1.cjs");
const id = "D162";
const setup = "E2E_SETUP_D162";
const url = route => new URL(route, BASE).href;
const actor = view => (view.harvest?.preview ?? view.public).players[0];
const options = v => v.free_action_hints?.exchanges ?? [];
const singleRate = (v, rate) => options(v).findIndex(a => a.CardAnytime?.card_id === id &&
  JSON.stringify(a.CardAnytime.payload.rate_mix) === JSON.stringify([[rate,1]]));

test("D162 Clay Firer: true on-play clay, both voluntary rates, exhaustion and replay", {
  timeout: 240000,
}, async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(chrome ? {executablePath:chrome}:{channel:"chrome"}),headless:true,
  });
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];
  page.on("pageerror",error=>errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{clay:3,food:12});
  let view=(await dealWithCards(api,{players:4,cardIds:[id,setup],
    overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["clay_pit","hollow"]);
  async function reachLessons(){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes("lessons"),quiet);
  }
  await reachLessons();
  await reload(page);
  view=(await playOccupationWithUi(page,setup)).view;
  view=await finishHarvestApi(api,view);
  assert.equal(owner(view).supply.clay,3);
  assert.ok(!options(view).some(a=>a.CardAnytime?.card_id===id));
  await reachLessons();
  const prior=owner(view).supply.clay;
  await reload(page);
  view=(await playOccupationWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.clay,prior+2);
  view=await finishHarvestApi(api,view);
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&singleRate(v,0)>=0&&singleRate(v,1)>=0,quiet);
  assert.equal(owner(view).supply.clay,5);
  const round=view.public.round;

  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{
      headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
    return raw;
  }

  for (const [rate,cost,gain] of [[0,2,1],[1,3,2]]){
    const index=singleRate(view,rate);
    assert.ok(index>=0,"each printed single rate is explicitly offered");
    const action=options(view)[index];
    const prior={...owner(view).supply};
    const workers=view.public.workers_placed;
    await reload(page);
    await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("exchange:"+index);
    if(rate===0){
      const raw=(await api("/api/save",{})).save_text;
      await page.locator("#cancel").click();
      assert.equal((await api("/api/save",{})).save_text,raw,"cancel is read-only");
      await page.locator("#free").click();
      await page.locator("#freeKind").selectOption("exchange:"+index);
    }
    const result=await uiPost(page,"/api/free",()=>page.locator("#confirm").click());
    assert.deepEqual(result.payload.action,action);
    view=result.view;
    assert.equal(owner(view).supply.clay,prior.clay-cost);
    assert.equal(owner(view).supply.stone,prior.stone+gain);
    assert.equal(view.public.round,round);
    assert.deepEqual(view.public.workers_placed,workers);
    const raw=await replay();
    if(rate===1){
      assert.equal(owner(view).supply.clay,0);
      assert.ok(!options(view).some(a=>a.CardAnytime?.card_id===id));
      const refused=await page.request.post(url("/api/free"),{data:{action}});
      assert.ok(!refused.ok(),"insufficient stock is rejected atomically");
      assert.equal((await api("/api/save",{})).save_text,raw);
    }
  }
  assert.deepEqual(errors,[]);
});
